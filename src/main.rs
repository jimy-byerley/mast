mod chart;
mod history;
mod model;
mod sailfishapp;
mod source;

fn main() {
    let code = sailfishapp::run(|| {
        // QML types of the `Mast 1.0` module get registered here
    });
    std::process::exit(code);
}
