import Foundation

// Measure only the local readers, without starting any provider CLI or printing account data.
@main struct Benchmark {
  static func main() async {
    let ledger = Ledger()
    let local = LocalLedger()
    let clock = ContinuousClock()
    for iteration in 0..<3 {
      let start = clock.now
      _ = await ledger.read()
      let split = clock.now
      _ = await local.read()
      let end = clock.now
      print(
        iteration == 0 ? "First scan" : "Repeat scan",
        "Ledger", split - start, "LocalLedger", end - split, "Total", end - start)
    }
  }
}
