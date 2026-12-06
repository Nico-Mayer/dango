// Every worktree builds this crate into one shared target folder, where the
// exe has the same file name for all of them. Cargo would then call one
// worktree's build fresh for another and run the wrong source. Naming a file
// that never exists makes cargo rebuild this small crate on every start.
fn main() {
    println!("cargo:rerun-if-changed=always-rebuild");
}
