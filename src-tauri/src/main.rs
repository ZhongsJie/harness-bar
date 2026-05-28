#[cfg(not(test))]
fn main() {
    harness_bar::run();
}

#[cfg(test)]
fn main() {}
