// sqlx::migrate! incrusta los archivos al compilar: recompilar si cambian.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
