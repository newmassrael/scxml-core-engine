// SCE-GENERATED — DO NOT EDIT
// source-hash: f9e05e015ac9bb84c7d2737fbe2c90037e959b423185054ff9753978ec134f53
// source: sce:std/hash/sha256.scxml
// SCE-MAP: sha256.scxml:34 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `Sha256`, a file of the
// module that calls it: a call is qualified by the enum
// (`Sha256.sha256(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_Sha256_f9e05e015ac9bb84 {}

public enum Sha256 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xf9e05e015ac9bb84

    public static let ROUND_CONSTANTS: [UInt32] = [1116352408, 1899447441, 3049323471, 3921009573, 961987163, 1508970993, 2453635748, 2870763221, 3624381080, 310598401, 607225278, 1426881987, 1925078388, 2162078206, 2614888103, 3248222580, 3835390401, 4022224774, 264347078, 604807628, 770255983, 1249150122, 1555081692, 1996064986, 2554220882, 2821834349, 2952996808, 3210313671, 3336571891, 3584528711, 113926993, 338241895, 666307205, 773529912, 1294757372, 1396182291, 1695183700, 1986661051, 2177026350, 2456956037, 2730485921, 2820302411, 3259730800, 3345764771, 3516065817, 3600352804, 4094571909, 275423344, 430227734, 506948616, 659060556, 883997877, 958139571, 1322822218, 1537002063, 1747873779, 1955562222, 2024104815, 2227730452, 2361852424, 2428436474, 2756734187, 3204031479, 3329325298]

    public static let INITIAL_HASH: [UInt32] = [1779033703, 3144134277, 1013904242, 2773480762, 1359893119, 2600822924, 528734635, 1541459225]


    public static func sha256(_ data: [UInt8]) -> [UInt8] {
        let n: UInt64 = UInt64(truncatingIfNeeded: data.count)
        let bits: UInt64 = n * 8
        let total: UInt64 = (n + 72) / 64 * 64
        var h0: UInt64 = UInt64(INITIAL_HASH[0])
        var h1: UInt64 = UInt64(INITIAL_HASH[1])
        var h2: UInt64 = UInt64(INITIAL_HASH[2])
        var h3: UInt64 = UInt64(INITIAL_HASH[3])
        var h4: UInt64 = UInt64(INITIAL_HASH[4])
        var h5: UInt64 = UInt64(INITIAL_HASH[5])
        var h6: UInt64 = UInt64(INITIAL_HASH[6])
        var h7: UInt64 = UInt64(INITIAL_HASH[7])
        var block: UInt64 = 0
        while block < total {
            var w: [UInt32] = []
            w.reserveCapacity(64)
            let last: Bool = block + 64 == total
            var a: UInt64 = h0
            var b: UInt64 = h1
            var c: UInt64 = h2
            var d: UInt64 = h3
            var e: UInt64 = h4
            var f: UInt64 = h5
            var g: UInt64 = h6
            var h: UInt64 = h7
            var t: UInt32 = 0
            while t < 64 {
                var word: UInt64 = 0
                if t < 16 {
                    if last && t >= 14 {
                        if t == 14 {
                            word = bits >> 32
                        } else {
                            word = bits & 0xFFFFFFFF
                        }
                    } else {
                        var j: UInt64 = 0
                        while j < 4 {
                            let p: UInt64 = block + UInt64(t * 4) + j
                            var part: UInt64 = 0
                            if p < n {
                                part = UInt64(data[Int(p)])
                            } else {
                                if p == n {
                                    part = 128
                                }
                            }
                            word = (word << 8 | part) & 0xFFFFFFFF
                            j = j + 1
                        }
                    }
                } else {
                    let back2: UInt32 = t - 2
                    let back7: UInt32 = t - 7
                    let back15: UInt32 = t - 15
                    let back16: UInt32 = t - 16
                    let x2: UInt64 = UInt64(w[Int(back2)])
                    let x7: UInt64 = UInt64(w[Int(back7)])
                    let x15: UInt64 = UInt64(w[Int(back15)])
                    let x16: UInt64 = UInt64(w[Int(back16)])
                    let sigma0: UInt64 = (x15 >> 7 | x15 << 25 ^ (x15 >> 18 | x15 << 14) ^ x15 >> 3) & 0xFFFFFFFF
                    let sigma1: UInt64 = (x2 >> 17 | x2 << 15 ^ (x2 >> 19 | x2 << 13) ^ x2 >> 10) & 0xFFFFFFFF
                    word = (sigma1 + x7 + sigma0 + x16) & 0xFFFFFFFF
                }
                let scheduled: UInt32 = UInt32(truncatingIfNeeded: word)
                w.append(scheduled)
                let k: UInt64 = UInt64(ROUND_CONSTANTS[Int(t)])
                let bigSigma1: UInt64 = (e >> 6 | e << 26 ^ (e >> 11 | e << 21) ^ (e >> 25 | e << 7)) & 0xFFFFFFFF
                let choice: UInt64 = (e & f ^ (e ^ 0xFFFFFFFF) & g) & 0xFFFFFFFF
                let t1: UInt64 = (h + bigSigma1 + choice + k + word) & 0xFFFFFFFF
                let bigSigma0: UInt64 = (a >> 2 | a << 30 ^ (a >> 13 | a << 19) ^ (a >> 22 | a << 10)) & 0xFFFFFFFF
                let majority: UInt64 = (a & b ^ a & c ^ b & c) & 0xFFFFFFFF
                let t2: UInt64 = (bigSigma0 + majority) & 0xFFFFFFFF
                h = g
                g = f
                f = e
                e = (d + t1) & 0xFFFFFFFF
                d = c
                c = b
                b = a
                a = (t1 + t2) & 0xFFFFFFFF
                t = t + 1
            }
            h0 = (h0 + a) & 0xFFFFFFFF
            h1 = (h1 + b) & 0xFFFFFFFF
            h2 = (h2 + c) & 0xFFFFFFFF
            h3 = (h3 + d) & 0xFFFFFFFF
            h4 = (h4 + e) & 0xFFFFFFFF
            h5 = (h5 + f) & 0xFFFFFFFF
            h6 = (h6 + g) & 0xFFFFFFFF
            h7 = (h7 + h) & 0xFFFFFFFF
            block = block + 64
        }
        var digest: [UInt64] = []
        digest.reserveCapacity(8)
        digest.append(h0)
        digest.append(h1)
        digest.append(h2)
        digest.append(h3)
        digest.append(h4)
        digest.append(h5)
        digest.append(h6)
        digest.append(h7)
        var out: [UInt8] = []
        out.reserveCapacity(32)
        for v in digest {
            let b3: UInt8 = UInt8(truncatingIfNeeded: v >> 24 & 255)
            let b2: UInt8 = UInt8(truncatingIfNeeded: v >> 16 & 255)
            let b1: UInt8 = UInt8(truncatingIfNeeded: v >> 8 & 255)
            let b0: UInt8 = UInt8(truncatingIfNeeded: v & 255)
            out.append(b3)
            out.append(b2)
            out.append(b1)
            out.append(b0)
        }
        return out
    }
}
