//! Production wiring: adapts the Workers runtime to [`Application`] and supplies
//! Cloudflare-backed ports.

use luncher_core::Timestamp;
use worker::js_sys::{self, Function, Reflect};
use worker::wasm_bindgen::JsCast;
use worker::{Context, Date, Env, Headers, event};

use crate::application::{Application, Method, Request, Response};
use crate::ports::{Clock, IdGen};

/// Reads the time from the JavaScript `Date`.
struct WorkerClock;

impl Clock for WorkerClock {
    fn now(&self) -> Timestamp {
        let millis =
            i64::try_from(Date::now().as_millis()).expect("current time fits in i64 millis");
        Timestamp::from_unix_millis(millis)
    }
}

/// Generates ids with the runtime's `crypto.randomUUID()`.
struct WorkerIdGen;

impl IdGen for WorkerIdGen {
    fn new_id(&self) -> String {
        let crypto =
            Reflect::get(&js_sys::global(), &"crypto".into()).expect("Workers expose crypto");
        let random_uuid: Function = Reflect::get(&crypto, &"randomUUID".into())
            .expect("Workers expose crypto.randomUUID")
            .unchecked_into();
        random_uuid
            .call0(&crypto)
            .ok()
            .and_then(|id| id.as_string())
            .expect("crypto.randomUUID returns a string")
    }
}

#[event(fetch)]
async fn fetch(
    mut req: worker::Request,
    _env: Env,
    _ctx: Context,
) -> worker::Result<worker::Response> {
    let app = Application::new(WorkerClock, WorkerIdGen);
    let body = req.text().await?;
    let request = Request {
        method: method(req.method()),
        path: req.path(),
        authorization: req.headers().get("authorization")?,
        body: (!body.is_empty()).then_some(body),
    };
    to_worker(app.handle(&request).await)
}

fn method(method: worker::Method) -> Method {
    match method {
        worker::Method::Get => Method::Get,
        _ => Method::Other,
    }
}

fn to_worker(response: Response) -> worker::Result<worker::Response> {
    match response.body {
        Some(body) => {
            let headers = Headers::new();
            headers.set("content-type", "application/json")?;
            Ok(worker::Response::ok(body)?
                .with_status(response.status)
                .with_headers(headers))
        }
        None => Ok(worker::Response::empty()?.with_status(response.status)),
    }
}
