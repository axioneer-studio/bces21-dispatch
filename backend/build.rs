// Recompile when a migration changes: `sqlx::migrate!` embeds the files (and their
// checksums) at compile time, but cargo does not track that directory on its own.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
