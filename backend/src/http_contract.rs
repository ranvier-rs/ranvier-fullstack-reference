/// The exact Ranvier candidate this backend pins (backend/Cargo.toml), reported
/// by both adapters' health endpoints. A test keeps it equal to the manifest.
pub const RANVIER_CANDIDATE: &str = "0.52.0-p5.1";

use ranvier_core::prelude::{Bus, Outcome};
use ranvier_runtime::ExecutionReport;
use serde::{Deserialize, Serialize};

use crate::domain::{
    AuthorizationFault, OrderAuthorizationRequest, OrderAuthorizationResult, OrderResources,
    authorization_workflow,
};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum AuthorizationEnvelope {
    Ok { result: OrderAuthorizationResult },
    Fault { fault: AuthorizationFault },
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct AuthorizationHttpResponse {
    status: u16,
    body: AuthorizationEnvelope,
}

impl AuthorizationHttpResponse {
    pub fn success(result: OrderAuthorizationResult) -> Self {
        Self {
            status: http::StatusCode::OK.as_u16(),
            body: AuthorizationEnvelope::Ok { result },
        }
    }

    pub fn fault(fault: AuthorizationFault) -> Self {
        let status = match fault.code.as_str() {
            "order_id_invalid"
            | "idempotency_key_invalid"
            | "customer_id_invalid"
            | "payment_reference_invalid"
            | "items_invalid"
            | "amount_invalid"
            | "currency_invalid"
            | "request_json_invalid" => http::StatusCode::BAD_REQUEST,
            "idempotency_key_conflict" | "decision_reconciliation_conflict" => {
                http::StatusCode::CONFLICT
            }
            "inventory_out_of_stock" | "payment_declined" => http::StatusCode::UNPROCESSABLE_ENTITY,
            _ => http::StatusCode::SERVICE_UNAVAILABLE,
        };
        Self {
            status: status.as_u16(),
            body: AuthorizationEnvelope::Fault { fault },
        }
    }

    pub fn invalid_json(adapter_step: &str) -> Self {
        Self::fault(AuthorizationFault {
            code: "request_json_invalid".to_string(),
            failed_step: adapter_step.to_string(),
            message: "request body did not match the typed order contract".to_string(),
            order_id: String::new(),
            idempotency_key: String::new(),
            retryable: false,
            operator_action_required: false,
            compensations: Vec::new(),
        })
    }

    pub fn status(&self) -> http::StatusCode {
        match http::StatusCode::from_u16(self.status) {
            Ok(status) => status,
            Err(_) => http::StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    pub fn body(&self) -> &AuthorizationEnvelope {
        &self.body
    }

    pub fn into_parts(self) -> (http::StatusCode, AuthorizationEnvelope) {
        let status = match http::StatusCode::from_u16(self.status) {
            Ok(status) => status,
            Err(_) => http::StatusCode::INTERNAL_SERVER_ERROR,
        };
        (status, self.body)
    }
}

pub async fn execute_authorization(
    request: OrderAuthorizationRequest,
    resources: &OrderResources,
    bus: &mut Bus,
    adapter_step: &str,
) -> AuthorizationHttpResponse {
    let fallback_request = request.clone();
    let operator_fault = |code: &str, message: &str| {
        AuthorizationHttpResponse::fault(AuthorizationFault {
            code: code.to_string(),
            failed_step: adapter_step.to_string(),
            message: message.to_string(),
            order_id: fallback_request.order_id.clone(),
            idempotency_key: fallback_request.idempotency_key.clone(),
            retryable: false,
            operator_action_required: true,
            compensations: Vec::new(),
        })
    };
    // The workflow runs without an Axon trace store, so the report is
    // `Unpersisted`; the other result-carrying variants are handled the same way.
    // `Unconfirmed` and `BlockedBeforeEffect` are unreachable without a store;
    // revisit them (keep the result and cleanup) if a store is configured.
    let outcome = match authorization_workflow()
        .execute(request, resources, bus)
        .await
    {
        ExecutionReport::Unpersisted { result, .. }
        | ExecutionReport::NotRequested { result, .. }
        | ExecutionReport::Recorded { result, .. } => result,
        ExecutionReport::Unconfirmed { .. } | ExecutionReport::BlockedBeforeEffect { .. } => {
            return operator_fault(
                "execution_persistence_unconfirmed",
                "domain workflow persistence was not confirmed; reconcile before retry",
            );
        }
    };
    match outcome {
        Outcome::Next(result) => AuthorizationHttpResponse::success(result),
        Outcome::Fault(fault) => AuthorizationHttpResponse::fault(fault),
        Outcome::Branch(_, _) | Outcome::Jump(_, _) | Outcome::Emit(_, _) => operator_fault(
            "unexpected_domain_control_flow",
            "domain workflow returned unsupported non-terminal control flow",
        ),
    }
}

#[cfg(test)]
mod candidate_identity_tests {
    #[test]
    fn reported_candidate_matches_the_pinned_dependency() {
        let manifest = include_str!("../Cargo.toml");
        let line = manifest
            .lines()
            .find(|line| line.trim_start().starts_with("ranvier-core"))
            .expect("ranvier-core dependency");
        let pinned = line
            .split("version = \"=")
            .nth(1)
            .and_then(|rest| rest.split('"').next())
            .expect("exact ranvier-core version");
        assert_eq!(super::RANVIER_CANDIDATE, pinned);
    }
}
