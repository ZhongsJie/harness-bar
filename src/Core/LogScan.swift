import Foundation

enum LogScan {
  // Antigravity stores tool artifacts alongside its transcripts. Only descend
  // into logs inside generated folders, without following directory symlinks.
  static func isTranscript(_ file: URL, in files: FileManager.DirectoryEnumerator) -> Bool {
    let path = file.path
    if path.hasSuffix("/.system_generated/logs/transcript.jsonl") { return true }
    if file.hasDirectoryPath, path.contains("/.system_generated/"),
      !path.hasSuffix("/.system_generated/logs")
    {
      files.skipDescendants()
    }
    return false
  }

  static func lineEnd(in bytes: Data, from offset: Int) -> Int {
    precondition(bytes.indices.contains(offset) || offset == bytes.endIndex)
    return bytes.withUnsafeBytes { (raw: UnsafeRawBufferPointer) in
      let index = offset - bytes.startIndex
      guard let base = raw.baseAddress,
        let match = memchr(base.advanced(by: index), 10, raw.count - index)
      else { return bytes.endIndex }
      return bytes.startIndex + base.distance(to: UnsafeRawPointer(match))
    }
  }
}
