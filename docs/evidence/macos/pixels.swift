import AppKit
let path = CommandLine.arguments[1]
guard let data = try? Data(contentsOf: URL(fileURLWithPath: path)),
      let rep = NSBitmapImageRep(data: data) else { exit(1) }
print("SIZE \(rep.pixelsWide)x\(rep.pixelsHigh)")
for p in [(10,10),(40,50),(100,60),(260,56),(450,60),(260,100)] {
    let c = rep.colorAt(x: p.0, y: p.1)
    print("PIXEL \(p.0),\(p.1) = \(c?.description ?? "nil")")
}
