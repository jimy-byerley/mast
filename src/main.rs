use std::ffi::CStr;

mod chart;
mod history;
mod model;
mod recorder;
mod sailfishapp;
mod source;

fn main() {
    let code = sailfishapp::run(|| {
        // usable from QML with `import Mast 1.0`
        let module = CStr::from_bytes_with_nul(b"Mast\0").expect("valid C string");
        let name = CStr::from_bytes_with_nul(b"MastModel\0").expect("valid C string");
        qmetaobject::qml_register_type::<model::monitor::MastModel>(module, 1, 0, name);
    });
    std::process::exit(code);
}
