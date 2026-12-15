use axum::{
    Json,
    extract::{FromRequest, FromRequestParts, Request},
    http::{StatusCode, request::Parts},
    response::{IntoResponse, Response},
};
use serde::{Serialize, de::DeserializeOwned};

/// Errores de la API. Todos se responden como `{"error":{"code","message"}}`
/// con un mensaje público genérico; el detalle queda solo en los logs.
#[derive(Debug)]
pub enum ApiError {
    NotFound,
    MethodNotAllowed,
    BadRequest,
    Validation(Vec<FieldError>),
    Conflict(&'static str),
    /// Sin sesión válida.
    Unauthorized,
    /// Login fallido (mensaje deliberadamente genérico).
    InvalidCredentials,
    /// Sesión válida sin permiso para el recurso.
    Forbidden,
    /// Falta o no coincide el token CSRF en una operación mutable.
    CsrfInvalid,
    TooManyRequests,
    /// Cuerpo mayor al límite permitido.
    PayloadTooLarge,
    /// Fallo interno no SQL (p. ej. hashing); el detalle va solo al log.
    Fault(String),
    Unavailable(sqlx::Error),
    Internal(sqlx::Error),
}

#[derive(Debug, Serialize)]
pub struct FieldError {
    pub field: &'static str,
    pub message: &'static str,
}

impl FieldError {
    pub fn new(field: &'static str, message: &'static str) -> Self {
        Self { field, message }
    }
}

impl From<sqlx::Error> for ApiError {
    fn from(error: sqlx::Error) -> Self {
        Self::Internal(error)
    }
}

#[derive(Serialize)]
struct ErrorBody {
    error: ErrorDetail,
}

#[derive(Serialize)]
struct ErrorDetail {
    code: &'static str,
    message: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    fields: Option<Vec<FieldError>>,
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let mut fields = None;
        let (status, code, message) = match self {
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "Recurso no encontrado"),
            Self::MethodNotAllowed => (
                StatusCode::METHOD_NOT_ALLOWED,
                "method_not_allowed",
                "Método no permitido",
            ),
            Self::BadRequest => (
                StatusCode::BAD_REQUEST,
                "bad_request",
                "Solicitud mal formada",
            ),
            Self::Validation(errors) => {
                fields = Some(errors);
                (
                    StatusCode::UNPROCESSABLE_ENTITY,
                    "validation_error",
                    "Datos no válidos",
                )
            }
            Self::Conflict(message) => (StatusCode::CONFLICT, "conflict", message),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "Se requiere iniciar sesión",
            ),
            Self::InvalidCredentials => (
                StatusCode::UNAUTHORIZED,
                "invalid_credentials",
                "Credenciales no válidas",
            ),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden", "Acceso denegado"),
            Self::CsrfInvalid => (
                StatusCode::FORBIDDEN,
                "csrf_invalid",
                "Token CSRF ausente o no válido",
            ),
            Self::TooManyRequests => (
                StatusCode::TOO_MANY_REQUESTS,
                "too_many_requests",
                "Demasiados intentos; inténtalo más tarde",
            ),
            Self::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                "El archivo supera el tamaño permitido",
            ),
            Self::Fault(detail) => {
                tracing::error!(%detail, "error interno");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "Error interno",
                )
            }
            Self::Unavailable(error) => {
                tracing::error!(%error, "base de datos no disponible");
                (
                    StatusCode::SERVICE_UNAVAILABLE,
                    "service_unavailable",
                    "Servicio no disponible",
                )
            }
            Self::Internal(error) => {
                tracing::error!(%error, "error de base de datos");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "internal_error",
                    "Error interno",
                )
            }
        };
        let body = ErrorBody {
            error: ErrorDetail {
                code,
                message,
                fields,
            },
        };
        (status, Json(body)).into_response()
    }
}

/// `Json` que rechaza con el error JSON de la API.
pub struct ApiJson<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequest<S> for ApiJson<T> {
    type Rejection = ApiError;

    async fn from_request(req: Request, state: &S) -> Result<Self, ApiError> {
        match Json::<T>::from_request(req, state).await {
            Ok(Json(value)) => Ok(Self(value)),
            Err(_) => Err(ApiError::BadRequest),
        }
    }
}

/// `Query` que rechaza con el error JSON de la API.
pub struct ApiQuery<T>(pub T);

impl<S: Send + Sync, T: DeserializeOwned> FromRequestParts<S> for ApiQuery<T> {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, ApiError> {
        axum::extract::Query::<T>::from_request_parts(parts, state)
            .await
            .map(|axum::extract::Query(value)| Self(value))
            .map_err(|_| ApiError::BadRequest)
    }
}
