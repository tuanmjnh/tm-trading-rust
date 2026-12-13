use chrono::{DateTime, TimeZone, Utc};
use mongodb::bson::{Bson, DateTime as BsonDateTime};

use crate::RepositoryError;

/// Converts a UTC instant to the BSON `DateTime` used by every collection we write.
pub(crate) fn timestamp(value: DateTime<Utc>) -> BsonDateTime {
    BsonDateTime::from_millis(value.timestamp_millis())
}

pub(crate) fn from_timestamp(value: BsonDateTime) -> Result<DateTime<Utc>, RepositoryError> {
    Utc.timestamp_millis_opt(value.timestamp_millis())
        .single()
        .ok_or(RepositoryError::CorruptRecord("invalid timestamp"))
}

/// Reads a numeric field that may have been written as `Int32`, `Int64`, or `Double`.
///
/// Legacy documents were written by a JavaScript driver that stores whole numbers as
/// integers and fractional ones as doubles, so a strict reader would reject valid rows.
pub(crate) fn number_as_f64(field: &'static str, value: &Bson) -> Result<f64, RepositoryError> {
    match value {
        Bson::Double(value) => Ok(*value),
        Bson::Int32(value) => Ok(f64::from(*value)),
        Bson::Int64(value) => Ok(*value as f64),
        _ => Err(RepositoryError::CorruptRecord(field)),
    }
}

/// True when MongoDB rejected a write because a unique index was violated.
pub(crate) fn is_duplicate_key(error: &mongodb::error::Error) -> bool {
    matches!(
        *error.kind,
        mongodb::error::ErrorKind::Write(mongodb::error::WriteFailure::WriteError(
            mongodb::error::WriteError { code: 11000, .. }
        ))
    )
}

/// Names why MongoDB rejected an operation, without repeating the driver's own report.
///
/// The driver renders a failure as `Kind: ..., labels: ..., source: ..., server response: ...`
/// where the response carries the whole command document, and several kinds render the server's
/// own message. Worker cycles and API errors both print this text, so only the command and write
/// codes are carried out; every other kind is named in fixed words.
pub(crate) fn failure_cause(error: &mongodb::error::Error) -> String {
    match *error.kind {
        mongodb::error::ErrorKind::Command(mongodb::error::CommandError {
            code,
            ref code_name,
            ..
        }) => rejected("server rejected the command", code, Some(code_name)),
        mongodb::error::ErrorKind::Write(mongodb::error::WriteFailure::WriteError(
            mongodb::error::WriteError {
                code,
                ref code_name,
                ..
            },
        )) => rejected("server rejected the write", code, code_name.as_deref()),
        mongodb::error::ErrorKind::Write(mongodb::error::WriteFailure::WriteConcernError(
            mongodb::error::WriteConcernError {
                code,
                ref code_name,
                ..
            },
        )) => rejected("write concern was not satisfied", code, Some(code_name)),
        mongodb::error::ErrorKind::InvalidArgument { .. } => {
            "an invalid argument was provided".to_owned()
        }
        mongodb::error::ErrorKind::BsonDeserialization(_)
        | mongodb::error::ErrorKind::BsonSerialization(_) => {
            "a value could not be encoded or decoded".to_owned()
        }
        mongodb::error::ErrorKind::InvalidTlsConfig { .. } => {
            "the TLS configuration is invalid".to_owned()
        }
        mongodb::error::ErrorKind::InsertMany(_) => "a bulk insert failed".to_owned(),
        mongodb::error::ErrorKind::BulkWrite(_) => "a bulk write failed".to_owned(),
        mongodb::error::ErrorKind::DnsResolve { .. } => "DNS resolution failed".to_owned(),
        mongodb::error::ErrorKind::GridFs(_) => "GridFS failed".to_owned(),
        mongodb::error::ErrorKind::Internal { .. } => {
            "the driver reported an internal error".to_owned()
        }
        mongodb::error::ErrorKind::Io(_) => "the connection failed".to_owned(),
        mongodb::error::ErrorKind::ConnectionPoolCleared { .. } => {
            "the connection pool was cleared".to_owned()
        }
        mongodb::error::ErrorKind::InvalidResponse { .. } => {
            "the server sent an invalid response".to_owned()
        }
        mongodb::error::ErrorKind::Transaction { .. } => "the transaction failed".to_owned(),
        mongodb::error::ErrorKind::SessionsNotSupported => {
            "the deployment does not support sessions".to_owned()
        }
        mongodb::error::ErrorKind::IncompatibleServer { .. } => {
            "the server is incompatible".to_owned()
        }
        mongodb::error::ErrorKind::ServerSelection { .. } => {
            "no server could be selected".to_owned()
        }
        mongodb::error::ErrorKind::Authentication { .. } => "authentication failed".to_owned(),
        mongodb::error::ErrorKind::MissingResumeToken => {
            "the change stream has no resume token".to_owned()
        }
        mongodb::error::ErrorKind::Shutdown => "the client was shut down".to_owned(),
        _ => "the reported cause is not safe to print".to_owned(),
    }
}

/// Renders the command or write code the server reported.
///
/// `codeName` is a field the server may omit, and the driver defaults it to an empty string, so
/// the name is carried only when it is actually present.
fn rejected(context: &str, code: i32, code_name: Option<&str>) -> String {
    match code_name.filter(|name| !name.is_empty()) {
        Some(name) => format!("the {context}: {name} (code {code})"),
        None => format!("the {context} (code {code})"),
    }
}

/// Reads an integral numeric field written as `Int32`, `Int64`, or an exact `Double`.
pub(crate) fn number_as_i64(field: &'static str, value: &Bson) -> Result<i64, RepositoryError> {
    match value {
        Bson::Int32(value) => Ok(i64::from(*value)),
        Bson::Int64(value) => Ok(*value),
        Bson::Double(value)
            if value.is_finite()
                && value.fract() == 0.0
                && *value >= i64::MIN as f64
                && *value <= i64::MAX as f64 =>
        {
            Ok(*value as i64)
        }
        _ => Err(RepositoryError::CorruptRecord(field)),
    }
}

#[cfg(test)]
mod tests {
    use super::{failure_cause, rejected};
    use mongodb::error::Error;

    #[test]
    fn a_rejected_code_carries_the_name_only_when_the_server_sent_one() {
        assert_eq!(
            rejected("server rejected the command", 20, Some("IllegalOperation")),
            "the server rejected the command: IllegalOperation (code 20)"
        );
        // `codeName` defaults to an empty string when the server omits it.
        assert_eq!(
            rejected("server rejected the write", 11000, Some("")),
            "the server rejected the write (code 11000)"
        );
        assert_eq!(
            rejected("write concern was not satisfied", 64, None),
            "the write concern was not satisfied (code 64)"
        );
    }

    #[test]
    fn an_unnamed_cause_does_not_repeat_the_driver_report() {
        let payload = "mongodb://user:hunter2@host".to_owned();
        let error = Error::custom(payload.clone());

        // The driver's own rendering carries the payload verbatim, which is why the cause is named
        // here instead of forwarding `{0}`.
        assert!(
            error.to_string().contains(&payload),
            "the driver stopped rendering its own payload, so this test no longer shows why the \
             cause is rewritten: {error}"
        );
        assert_eq!(
            failure_cause(&error),
            "the reported cause is not safe to print"
        );
    }
}
