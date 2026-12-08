// SPDX-License-Identifier: GPL-3.0-or-later
// In Lines — Bonjour (DNS-SD) presence on the local network.
//
// The advertised service name is random and changes on every launch, so it
// cannot be used to track the device. Whoever answers at a discovered
// address must still authenticate as a paired device with its hybrid
// (Ed25519 + ML-DSA-65) identity.

import Foundation
import Network

final class Bonjour: @unchecked Sendable {
    static let type = "_inlines._tcp"
    private var service: NetService?
    private var browser: NWBrowser?
    private let queue = DispatchQueue(label: "app.inlines.bonjour")

    func publish(port: UInt16) {
        let name = "inlines-" + UUID().uuidString.prefix(8).lowercased()
        let s = NetService(domain: "local.", type: Self.type + ".", name: String(name), port: Int32(port))
        s.publish()
        service = s
    }

    func browse(found: @escaping (String) -> Void) {
        let b = NWBrowser(for: .bonjour(type: Self.type, domain: nil), using: .tcp)
        b.browseResultsChangedHandler = { [weak self] results, _ in
            for r in results {
                guard case .service = r.endpoint else { continue }
                self?.resolve(r.endpoint, found: found)
            }
        }
        b.start(queue: queue)
        browser = b
    }

    private func resolve(_ endpoint: NWEndpoint, found: @escaping (String) -> Void) {
        let c = NWConnection(to: endpoint, using: .tcp)
        c.stateUpdateHandler = { state in
            if case .ready = state, let remote = c.currentPath?.remoteEndpoint,
               case let .hostPort(host, port) = remote {
                var h = "\(host)"
                if let pct = h.firstIndex(of: "%") { h = String(h[..<pct]) }
                let addr = h.contains(":") ? "[\(h)]:\(port.rawValue)" : "\(h):\(port.rawValue)"
                c.cancel()
                found(addr)
            } else if case .failed = state {
                c.cancel()
            }
        }
        c.start(queue: queue)
    }

    func stop() {
        service?.stop()
        service = nil
        browser?.cancel()
        browser = nil
    }
}
