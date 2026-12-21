use axum::{
    http::{header, HeaderValue},
    response::{IntoResponse, Response},
    Json,
};
use clinic_domain::shared::error::DomainError;
use tracing::{error, warn};
use uuid::Uuid;

/// HTTP error wrapper producing RFC 7807 `application/problem+json` responses with safe redaction.
pub struct ApiError {
    pub inner: DomainError,
    pub request_id: Uuid,
}

impl ApiError {
    pub fn new(inner: DomainError, request_id: Uuid) -> Self {
        Self { inner, request_id }
    }
}

impl From<DomainError> for ApiError {
    fn from(inner: DomainError) -> Self {
        Self {
            inner,
            request_id: Uuid::now_v7(),
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        match &self.inner {
            DomainError::Internal(detail) => {
                error!(request_id = %self.request_id, internal_error = %detail, "internal server error");
            }
            DomainError::StateMachineViolation {
                internal_detail, ..
            } => {
                warn!(request_id = %self.request_id, db_violation = %internal_detail, "domain state machine violation");
            }
            _ => {}
        }

        let status = self.inner.status_code();
        let retry_after = self.inner.retry_after_seconds();
        let problem = self.inner.to_problem(self.request_id);
        let mut resp = (status, Json(problem)).into_response();
        resp.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        if let Some(secs) = retry_after {
            if let Ok(hv) = HeaderValue::from_str(&secs.to_string()) {
                resp.headers_mut().insert(header::RETRY_AFTER, hv);
            }
        }
        resp
    }
}
