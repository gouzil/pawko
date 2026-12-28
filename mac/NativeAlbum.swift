import Foundation

// Only the trusted host may pass already-authorized in-memory copies here.
enum NativeAlbum {
    #if PAWKO_NATIVE_TESTING
    private(set) static var testFrees = 0
    #endif
    static func render(_ photos: [Data], cover: Int, package: UInt32, version: UInt32? = nil) -> Data? {
        guard !photos.isEmpty, photos.count <= 60, cover > 0, cover <= photos.count else { return nil }
        var total = 0
        for photo in photos {
            let (next, overflow) = total.addingReportingOverflow(photo.count)
            guard !overflow, next <= 6 * 1024 * 1024 else { return nil }
            total = next
        }
        var binding = PawkoBinding()
        guard pawko_album_binding(package, &binding) == 0 else { return nil }
        func invoke(_ index: Int, _ entries: [PawkoPhoto]) -> Data? {
            if index == photos.count {
                var result = PawkoBuffer()
                let code = entries.withUnsafeBufferPointer {
                    pawko_album_render($0.baseAddress, $0.count, cover, package, version ?? binding.interface_version, &result)
                }
                guard code == 0, let pointer = result.data else { return nil }
                defer {
                    pawko_album_buffer_free(result)
                    #if PAWKO_NATIVE_TESTING
                    testFrees += 1
                    #endif
                }
                return Data(bytes: pointer, count: result.len)
            }
            return photos[index].withUnsafeBytes { bytes in
                var next = entries
                next.append(PawkoPhoto(data: bytes.baseAddress?.assumingMemoryBound(to: UInt8.self), len: bytes.count))
                return invoke(index + 1, next)
            }
        }
        return invoke(0, [])
    }
}
