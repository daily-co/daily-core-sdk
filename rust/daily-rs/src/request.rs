use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll};

use serde_json::Value;
use tokio::sync::oneshot;

use crate::error::{Error, Result};

/// Sends the result of a request when its `request-completed` event arrives.
pub(crate) type Completion = oneshot::Sender<Result<Value>>;

/// The result of a [`CallClient`](crate::CallClient) request.
///
/// The request is sent to Daily Core when the method is called, not when this
/// future is first polled. Await it to get the result, or drop it if you don't
/// need the result: dropping it doesn't cancel the request.
///
/// Outside of async code, [`wait()`](Request::wait) blocks until the result
/// arrives.
#[must_use = "the request is sent even if this is dropped; await it to get the result"]
pub struct Request<T> {
    state: State,
    map: fn(Value) -> Result<T>,
}

enum State {
    Pending(oneshot::Receiver<Result<Value>>),
    Ready(Option<Result<Value>>),
}

impl<T> Request<T> {
    pub(crate) fn pending(
        receiver: oneshot::Receiver<Result<Value>>,
        map: fn(Value) -> Result<T>,
    ) -> Self {
        Self {
            state: State::Pending(receiver),
            map,
        }
    }

    pub(crate) fn ready(result: Result<Value>, map: fn(Value) -> Result<T>) -> Self {
        Self {
            state: State::Ready(Some(result)),
            map,
        }
    }

    /// Blocks the current thread until the result arrives.
    ///
    /// # Panics
    ///
    /// Panics if called from inside an async runtime, which it would block.
    /// Await the request there instead.
    pub fn wait(self) -> Result<T> {
        let result = match self.state {
            State::Pending(receiver) => receiver.blocking_recv().unwrap_or(Err(Error::Released)),
            State::Ready(result) => result.expect("request result already taken"),
        };
        result.and_then(self.map)
    }
}

impl<T> Future for Request<T> {
    type Output = Result<T>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let this = self.get_mut();
        let result = match &mut this.state {
            State::Pending(receiver) => match Pin::new(receiver).poll(cx) {
                Poll::Pending => return Poll::Pending,
                Poll::Ready(result) => result.unwrap_or(Err(Error::Released)),
            },
            State::Ready(result) => result.take().expect("Request polled after completion"),
        };
        Poll::Ready(result.and_then(this.map))
    }
}

impl<T> std::fmt::Debug for Request<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Request").finish_non_exhaustive()
    }
}

/// For requests without a result.
pub(crate) fn unit(_: Value) -> Result<()> {
    Ok(())
}

/// For requests whose result is the JSON Daily Core returns.
pub(crate) fn typed<T: serde::de::DeserializeOwned>(value: Value) -> Result<T> {
    serde_json::from_value(value).map_err(|err| Error::InvalidResponse(err.to_string()))
}

#[cfg(test)]
pub(crate) fn value(value: Value) -> Result<Value> {
    Ok(value)
}

/// The result of a `request-completed` event: `requestSuccess`, or an error
/// with the message of `requestError`.
pub(crate) fn completion_result(event: &mut serde_json::Map<String, Value>) -> Result<Value> {
    if let Some(success) = event.remove("requestSuccess") {
        Ok(success)
    } else if let Some(error) = event.get("requestError") {
        let message = error
            .get("msg")
            .and_then(Value::as_str)
            .map(String::from)
            .unwrap_or_else(|| error.to_string());
        Err(Error::Request(message))
    } else {
        Ok(Value::Null)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn completion(event: Value) -> Result<Value> {
        let Value::Object(mut map) = event else {
            unreachable!()
        };
        completion_result(&mut map)
    }

    #[test]
    fn success() {
        let event = json!({"action": "request-completed", "requestId": {"id": 1}, "requestSuccess": {"a": 1}});
        assert_eq!(completion(event), Ok(json!({"a": 1})));
    }

    #[test]
    fn error() {
        let event = json!({"action": "request-completed", "requestId": {"id": 1}, "requestError": {"msg": "nope"}});
        assert_eq!(completion(event), Err(Error::Request("nope".into())));
    }

    #[test]
    fn no_result() {
        let event = json!({"action": "request-completed", "requestId": {"id": 1}});
        assert_eq!(completion(event), Ok(Value::Null));
    }

    #[test]
    fn wait_ready() {
        let request = Request::ready(Ok(json!(1)), value);
        assert_eq!(request.wait(), Ok(json!(1)));
    }

    #[test]
    fn dropped_completion_is_released() {
        let (sender, receiver) = oneshot::channel();
        drop(sender);
        assert_eq!(
            Request::pending(receiver, unit).wait(),
            Err(Error::Released)
        );
    }
}
