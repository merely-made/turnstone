fn main() {
    let bound = std::env::args()
        .nth(1)
        .expect("explicit step bound")
        .parse()
        .expect("u32 step bound");
    println!(
        "{}",
        graphshell::projection_dynamics_receipt::catalog_receipt_for(
            bound,
            &std::env::args().nth(2).unwrap_or_else(|| "grid".into())
        )
        .expect("bound practice dynamics")
    );
}
