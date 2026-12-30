// Fetch a model into an explicit test directory, independently of user settings.
fn main() -> Result<(), String> {
    let mut args = std::env::args().skip(1);
    let path = std::path::PathBuf::from(args.next().ok_or("missing directory")?);
    for id in args {
        let p = sona::packs::optional(&id)?;
        sona::packs::install(&path, p, &false.into(), |n| {
            if n % 20 == 0 {
                println!("{id} {n}%")
            }
        })?;
        let model = tinyasr::Models::load_file(
            p.file(&path),
            std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("models/silero_vad.onnx"),
        )?;
        println!("{} {:?}", id, model.langs());
        assert_eq!(model.langs(), p.codes);
    }
    Ok(())
}
