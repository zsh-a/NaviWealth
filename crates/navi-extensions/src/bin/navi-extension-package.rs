//! Build-time bridge to the pinned NSH package library. Key files are created
//! only in the caller-provided scratch directory and never printed.
use navi_extensions::{Package, build_package};
use nsh_package::{Certificate, SecretKey};
use std::{fs, path::Path};

fn run(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    match args {
        [command, directory] if command == "keygen" => {
            let directory = Path::new(directory);
            fs::create_dir_all(directory)?;
            let root = SecretKey::generate()?;
            let release = SecretKey::generate()?;
            let certificate = nsh_package::certify(
                &root,
                &release.public(),
                &["io.naviwealth.extension.*".into()],
                0,
                u64::MAX,
            );
            for (name, value) in [
                ("root.pub", root.public().to_base64()),
                ("release.secret", release.to_base64()),
                ("release.cert", certificate.to_json()),
            ] {
                use std::io::Write;
                let mut options = fs::OpenOptions::new();
                options.write(true).create_new(true);
                #[cfg(unix)]
                {
                    use std::os::unix::fs::OpenOptionsExt;
                    options.mode(0o600);
                }
                options.open(directory.join(name))?.write_all(value.as_bytes())?;
            }
        }
        [command, manifest, script, directory, output] if command == "pack" => {
            let directory = Path::new(directory);
            let manifest = fs::read(manifest)?;
            let script = fs::read_to_string(script)?;
            let key = SecretKey::from_base64(&fs::read_to_string(directory.join("release.secret"))?)?;
            let cert = Certificate::from_json(&fs::read_to_string(directory.join("release.cert"))?)?;
            let bytes = build_package(&manifest, &script, &key, &cert)?;
            Package::parse_with_root(&bytes, &fs::read_to_string(directory.join("root.pub"))?)?;
            fs::write(output, bytes)?;
        }
        [command, input, root] if command == "inspect" => {
            let package = Package::parse_with_root(&fs::read(input)?, &fs::read_to_string(root)?)?;
            println!("{}", serde_json::to_string(&serde_json::json!({ "manifest": package.manifest_json(), "script": package.script }))?);
        }
        [command, input, root] if command == "inspect-revision" => {
            let (manifest, script) = Package::inspect_signed_revision(&fs::read(input)?, &fs::read_to_string(root)?)?;
            println!("{}", serde_json::to_string(&serde_json::json!({ "manifest": manifest, "script": script }))?);
        }
        _ => return Err("Usage: navi-extension-package keygen <directory> | pack <manifest.json> <module.js> <key-directory> <output.nshpkg> | inspect <input.nshpkg> <root.pub> | inspect-revision <input.nshpkg> <root.pub>".into()),
    }
    Ok(())
}

fn main() {
    if let Err(error) = run(&std::env::args().skip(1).collect::<Vec<_>>()) {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
