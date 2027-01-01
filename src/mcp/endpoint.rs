//! Share stdio framing, cancellation and protocol negotiation. The bundled
//! VST3 helper only links the instrument handler and its public schema.
use super::{Mode, Result, Value, Workspace, access, vst_tools};

pub(super) trait Endpoint: Clone + Send + 'static {
    fn mode(&self) -> Mode;
    fn tools(&self) -> Vec<Value>;
    fn invoke(&self, name: &str, args: Value, cancelled: &dyn Fn() -> bool) -> Result<Value>;
    fn read(&self, _uri: &str) -> Result<Value> {
        Err("This VST session has no score resources.".into())
    }
    fn connect(&self, _request: &Value) -> Option<access::Connection> {
        None
    }
}

impl Endpoint for vst_tools::Session {
    fn mode(&self) -> Mode {
        Mode::Vst
    }
    fn tools(&self) -> Vec<Value> {
        vst_tools::tools()
    }
    fn invoke(&self, name: &str, args: Value, cancelled: &dyn Fn() -> bool) -> Result<Value> {
        self.call(name, args, cancelled)
    }
}

#[derive(Clone)]
pub(super) struct Score(pub Workspace, pub Mode);
impl Endpoint for Score {
    fn mode(&self) -> Mode {
        self.1
    }
    fn tools(&self) -> Vec<Value> {
        self.1.tools()
    }
    fn invoke(&self, name: &str, args: Value, cancelled: &dyn Fn() -> bool) -> Result<Value> {
        super::call(&self.0, name, args, cancelled)
    }
    fn read(&self, uri: &str) -> Result<Value> {
        super::resource(&self.0, uri, self.1)
    }
    fn connect(&self, request: &Value) -> Option<access::Connection> {
        access::Connection::open(&self.0, self.1, request).ok()
    }
}
