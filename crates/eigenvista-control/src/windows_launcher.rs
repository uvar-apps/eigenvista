use crate::{
    RpcError, windows_descriptor,
    windows_fs::{self, LocalPath, StagedFile},
};
use std::{
    ffi::OsStr,
    io::{self, Write},
    path::{Path, PathBuf},
    process::Command,
    ptr::null_mut,
};

fn argument_path(value: &str) -> Result<PathBuf, RpcError> {
    let invalid = || {
        RpcError::new(
            -32602,
            "invalid_params",
            "Choose an absolute local Windows directory",
        )
    };
    let path = PathBuf::from(value);
    if !path.is_absolute() {
        return Err(invalid());
    }
    LocalPath::parse(&path).map_err(|_| invalid())?;
    Ok(path)
}

fn selected_folders(args: &[String]) -> Result<(PathBuf, Vec<PathBuf>), RpcError> {
    let mut workspace = None;
    let mut inputs = Vec::new();
    let mut args = args.iter();
    while let Some(flag) = args.next() {
        let missing = || {
            RpcError::new(
                -32602,
                "invalid_params",
                format!("Missing directory for {flag}"),
            )
        };
        match flag.as_str() {
            "--workspace" if workspace.is_none() => {
                workspace = Some(argument_path(args.next().ok_or_else(missing)?)?);
            }
            "--input" => {
                inputs.try_reserve(1).map_err(RpcError::io)?;
                inputs.push(argument_path(args.next().ok_or_else(missing)?)?);
            }
            _ => {
                return Err(RpcError::new(
                    -32602,
                    "invalid_params",
                    "Unknown or repeated launch argument; use launch --help",
                ));
            }
        }
    }
    let workspace = match workspace {
        Some(path) => path,
        None => std::env::var_os("USERPROFILE")
            .map(|home| PathBuf::from(home).join("Documents").join("EigenVista"))
            .ok_or_else(|| {
                RpcError::new(
                    -32602,
                    "invalid_params",
                    "Use --workspace to choose a working folder",
                )
            })?,
    };
    Ok((workspace, inputs))
}

fn directory(path: &Path) -> Result<LocalPath, RpcError> {
    LocalPath::parse(path).map_err(RpcError::io)
}

/// Start the packaged desktop in the existing opt-in control mode.
pub fn launch_installed(args: &[String]) -> Result<(), RpcError> {
    if args == ["--help"] || args == ["-h"] {
        println!(
            "Usage: eigenvista-ctl launch [--workspace ABSOLUTE_DIR] [--input ABSOLUTE_DIR ...]\n\
             Starts the installed Windows EigenVista and prints a nonsecret session-note path.\n\
             Defaults to Documents\\EigenVista under your Windows user profile.\n\
             Keep this terminal open and give your agent the session note, never the connection contents."
        );
        return Ok(());
    }
    let (workspace, extra_inputs) = selected_folders(args)?;
    let client = std::env::current_exe().map_err(RpcError::io)?;
    let install = client
        .parent()
        .ok_or_else(|| RpcError::io("The packaged helper must be beside the app"))?;
    let desktop = install.join("eigenvista-desktop.exe");
    let connector = install.join("AI-connector");
    let instructions = connector.join("SKILL.md");
    if !desktop.is_file() || !instructions.is_file() {
        return Err(RpcError::io(
            "Keep the helper, application and AI-connector folder together in the Windows installation",
        ));
    }

    let inputs = workspace.join("Inputs");
    let sessions = workspace.join("Sessions");
    let mut roots = vec![
        inputs.clone(),
        connector.join("examples"),
        connector.join("palettes"),
    ];
    roots.extend(extra_inputs);
    for path in &roots[1..] {
        directory(path)?.open_directory().map_err(RpcError::io)?;
    }
    let _inputs = directory(&inputs)?
        .create_directories()
        .map_err(RpcError::io)?;
    let sessions_dir = directory(&sessions)?
        .create_directories()
        .map_err(RpcError::io)?;
    let session_name = format!("session.{}", crate::random_hex(16)?);
    let name = windows_fs::name(OsStr::new(&session_name)).map_err(RpcError::io)?;
    let session_dir = windows_descriptor::create_private_directory(sessions_dir.last(), &name)?;
    let session = sessions.join(session_name);
    let results = session.join("Results");
    let temporary = session.join("Temporary");
    let _results = directory(&results)?
        .create_directories()
        .map_err(RpcError::io)?;
    let _temporary = directory(&temporary)?
        .create_directories()
        .map_err(RpcError::io)?;

    let connection = session.join("connection.json");
    let note_path = session.join("session-note.txt");
    let note_leaf = windows_fs::name(OsStr::new("session-note.txt")).map_err(RpcError::io)?;
    let draft_leaf = windows_fs::name(OsStr::new(".session-note-draft")).map_err(RpcError::io)?;
    let mut note = StagedFile::new(&session_dir, &draft_leaf, null_mut()).map_err(RpcError::io)?;
    writeln!(
        note.file(),
        "EigenVista AI connection (nonsecret paths only)\n\
        App: {}\nClient: {}\nConnection file: {}\nInstructions: {}",
        install.display(),
        client.display(),
        connection.display(),
        instructions.display()
    )
    .map_err(RpcError::io)?;
    for root in &roots {
        writeln!(note.file(), "Input folder: {}", root.display()).map_err(RpcError::io)?;
    }
    writeln!(note.file(), "Output folder: {}", results.display()).map_err(RpcError::io)?;
    note.file().sync_all().map_err(RpcError::io)?;
    note.publish(&session_dir, &note_leaf, false)
        .map_err(RpcError::io)?;
    println!("Session note: {}", note_path.display());
    println!("Give your agent this filename. Keep this terminal open.");
    io::stdout().flush().map_err(RpcError::io)?;

    let mut command = Command::new(desktop);
    command
        .current_dir(install)
        .arg("--control-file")
        .arg(connection);
    for root in roots.iter().chain(std::iter::once(&results)) {
        command.arg("--control-root").arg(root);
    }
    command
        .env("TMPDIR", &temporary)
        .env("TMP", &temporary)
        .env("TEMP", &temporary);
    let status = command.status().map_err(RpcError::io)?;
    if !status.success() {
        return Err(RpcError::io(format!(
            "The connected application exited with {status}"
        )));
    }
    Ok(())
}
