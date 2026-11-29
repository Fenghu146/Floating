import Foundation
import CoreGraphics

let x = CGFloat((CommandLine.arguments[1] as NSString).doubleValue)
let y = CGFloat((CommandLine.arguments[2] as NSString).doubleValue)
let point = CGPoint(x: x, y: y)
let result = CGWarpMouseCursorPosition(point)
CGAssociateMouseAndMouseCursorPosition(1)
usleep(120000)
print("WARP \(x),\(y) result=\(result)")
