// DDD role: ValueObject

package schemas

// #LifecycleTag is the canonical byte encoding of LifecycleState. The
// domain enum is #[repr(u8)] and these are its discriminants.
// DDD role: ValueObject
#LifecycleTag: 0 | 1 | 2 | 3

// #MplexTag is a known biased mplex wire byte (rsync.h msgcode + 7).
// Any other byte is preserved as Unknown(byte), so the wire type is uint8.
// DDD role: ValueObject
#MplexTag: 7 | 8 | 9 | 10 | 11 | 12 | 13 | 14 | 15 | 16 | 17 | 29 | 40 | 49 | 93 | 107 | 108 | 109

// #WireTagByte is the full decoded domain: a known tag or a preserved byte.
// DDD role: ValueObject
#WireTagByte: #MplexTag | uint8

// #SerialDataBits is the accepted data-bit width of a serial port.
// DDD role: ValueObject
#SerialDataBits: 5 | 6 | 7 | 8
