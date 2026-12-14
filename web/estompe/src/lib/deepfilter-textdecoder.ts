if (typeof globalThis.TextDecoder === 'undefined') {
  globalThis.TextDecoder = class {
    decode(octets?: AllowSharedBufferSource) {
      if (!octets) return ''
      const u = octets instanceof Uint8Array ? octets : ArrayBuffer.isView(octets) ? new Uint8Array(octets.buffer, octets.byteOffset, octets.byteLength) : new Uint8Array(octets)
      let s = ''
      for (let i = 0; i < u.length; i++) s += String.fromCharCode(u[i])
      return s
    }
  } as unknown as typeof TextDecoder
}
