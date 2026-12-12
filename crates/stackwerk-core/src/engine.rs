//! The request/response boundary of the engine.
//!
//! A request is a JSON object `{"method": "...", "params": ...}` (`params` is
//! optional). The reply is either `{"result": ...}` or
//! `{"error": {"code": "...", "message": "..."}}`. Request ids are handled by
//! the caller (the engine host in the desktop app).

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::EngineInfo;

/// Every method the engine understands.
pub const METHODS: &[&str] = &["engine.info", "engine.ping"];

/// Machine-readable error codes of the engine API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum ErrorCode {
    /// The request is not a JSON object with a string `method`.
    InvalidRequest,
    /// The method does not exist.
    MethodNotFound,
}

#[derive(Deserialize)]
struct Request {
    method: String,
    #[serde(default)]
    params: Value,
}

type Outcome = Result<Value, (ErrorCode, String)>;

/// The engine state. One instance lives as long as the engine process.
#[derive(Debug, Default)]
pub struct Engine {
    requests: u64,
}

impl Engine {
    /// Creates an engine with no work done yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Number of requests handled so far (including failed ones).
    #[must_use]
    pub fn requests(&self) -> u64 {
        self.requests
    }

    /// Handles one JSON request and returns the JSON reply.
    pub fn dispatch(&mut self, request: &str) -> String {
        self.requests += 1;
        let outcome = match serde_json::from_str::<Request>(request) {
            Ok(request) => self.handle(&request.method, &request.params),
            Err(error) => Err((ErrorCode::InvalidRequest, error.to_string())),
        };
        reply(outcome)
    }

    fn handle(&self, method: &str, params: &Value) -> Outcome {
        match method {
            "engine.info" => Ok(json!(EngineInfo::current())),
            "engine.ping" => Ok(json!({ "echo": params, "requests": self.requests })),
            other => Err((
                ErrorCode::MethodNotFound,
                format!("unknown method \"{other}\""),
            )),
        }
    }
}

fn reply(outcome: Outcome) -> String {
    match outcome {
        Ok(result) => json!({ "result": result }),
        Err((code, message)) => json!({ "error": { "code": code, "message": message } }),
    }
    .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(engine: &mut Engine, request: &str) -> Value {
        serde_json::from_str(&engine.dispatch(request)).unwrap()
    }

    #[test]
    fn info_reports_the_engine() {
        let mut engine = Engine::new();
        let reply = call(&mut engine, r#"{"method":"engine.info"}"#);
        assert_eq!(reply["result"]["name"], "StackWerk Engine");
        assert_eq!(reply["result"]["version"], crate::VERSION);
        assert!(reply["result"]["threads"].as_u64().unwrap() >= 1);
    }

    #[test]
    fn ping_echoes_params_and_counts_requests() {
        let mut engine = Engine::new();
        let first = call(&mut engine, r#"{"method":"engine.ping","params":{"n":42}}"#);
        assert_eq!(first["result"]["echo"]["n"], 42);
        assert_eq!(first["result"]["requests"], 1);
        let second = call(&mut engine, r#"{"method":"engine.ping"}"#);
        assert_eq!(second["result"]["echo"], Value::Null);
        assert_eq!(second["result"]["requests"], 2);
        assert_eq!(engine.requests(), 2);
    }

    #[test]
    fn unknown_method_is_an_error() {
        let mut engine = Engine::new();
        let reply = call(&mut engine, r#"{"method":"stack.magic"}"#);
        assert_eq!(reply["error"]["code"], "methodNotFound");
        assert_eq!(reply["error"]["message"], "unknown method \"stack.magic\"");
    }

    #[test]
    fn malformed_requests_are_errors() {
        let mut engine = Engine::new();
        for request in ["", "not json", "[]", r#"{"params":1}"#, r#"{"method":7}"#] {
            let reply = call(&mut engine, request);
            assert_eq!(
                reply["error"]["code"], "invalidRequest",
                "request: {request}"
            );
        }
        assert_eq!(engine.requests(), 5);
    }

    #[test]
    fn every_listed_method_is_handled() {
        let mut engine = Engine::new();
        for method in METHODS {
            let reply = call(&mut engine, &json!({ "method": method }).to_string());
            assert!(reply.get("result").is_some(), "{method} failed: {reply}");
        }
    }
}
