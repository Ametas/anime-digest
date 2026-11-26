// sqlx::migrate! встраивает каталог миграций при компиляции, но cargo не замечает новые файлы в нём:
// без этой строки библиотека остаётся со старым списком и падает с VersionMissing(N) на мигрированной базе.
fn main() {
    println!("cargo:rerun-if-changed=migrations");
}
