//! Embed the Explorer icon using the Windows SDK required by MSVC builds.
use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-env-changed=WindowsSdkDir");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let sdk = env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(
                env::var_os("ProgramFiles(x86)").expect("Windows SDK requires ProgramFiles(x86)"),
            )
            .join("Windows Kits/10")
        });
    let mut compilers: Vec<_> = fs::read_dir(sdk.join("bin"))
        .expect("Install the Windows 10/11 SDK")
        .filter_map(Result::ok)
        .map(|entry| entry.path().join("x64/rc.exe"))
        .filter(|path| path.is_file())
        .collect();
    compilers.sort();
    let compiler = compilers
        .last()
        .expect("Windows SDK resource compiler rc.exe not found");
    let output = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let icon = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap()).join("assets/app.ico");
    let script = output.join("app.rc");
    let resource = output.join("app.res");
    fs::write(
        &script,
        format!(
            "1 ICON \"{}\"\n",
            icon.display().to_string().replace('\\', "/")
        ),
    )
    .unwrap();
    let status = Command::new(compiler)
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg(&script)
        .status()
        .expect("Run Windows resource compiler");
    assert!(status.success(), "Failed to compile the application icon");
    println!(
        "cargo:rustc-link-arg-bin=chinaslop-tracker-windows={}",
        resource.display()
    );
}
