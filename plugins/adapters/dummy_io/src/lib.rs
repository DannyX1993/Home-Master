use wit_bindgen::rt::{Bytes, Stream};

wit_bindgen::generate!({
    world: "dummy-io-adapter",
    path: "wit/dummy-io.wit",
});

struct MyAdapter;

impl exports::homemaster::sample::dummy_io_adapter::Guest for MyAdapter {
    fn init(_state_blob: Option<Vec<u8>>) -> Result<(), String> {
        println!("Dummy I/O Adapter initialized");
        Ok(())
    }

    fn tick() {
        println!("Dummy I/O Adapter tick");
    }

    fn shutdown() -> Result<(), String> {
        println!("Dummy I/O Adapter shutting down");
        Ok(())
    }
}

export!(MyAdapter);
