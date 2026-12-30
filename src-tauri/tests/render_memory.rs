//! What a tiled render holds, against what the budget's render estimate prices it at.
//!
//! An 8-bit picture is kept as bytes and converted to linear float when it is drawn. The render
//! is meant to make that conversion once and share it. It made one per worker thread instead,
//! so a magic-wand click on a 19.7 MP photograph held eight float copies of it, about 3 GB, while
//! the estimate counted one.
//!
//! The allocator counts every thread, so this file holds one test.
use photoforge_lib::layers::{
    render_document_streaming, render_document_tiled_with_threads, LayerContent, LayerDocument,
    LayerPixelStore, RenderOptions, DEFAULT_TILE_SIZE,
};
use photoforge_lib::operations::structure::new_layer;
use photoforge_lib::pixel::DocumentPrecision;
use photoforge_lib::resources::ResourceEstimate;
use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering};

struct Counting;
static CURRENT: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

// SAFETY: forwards every call to the system allocator unchanged and only counts sizes.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc(layout);
        if !pointer.is_null() {
            let now = CURRENT.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
            PEAK.fetch_max(now, Ordering::SeqCst);
        }
        pointer
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let pointer = System.alloc_zeroed(layout);
        if !pointer.is_null() {
            let now = CURRENT.fetch_add(layout.size(), Ordering::SeqCst) + layout.size();
            PEAK.fetch_max(now, Ordering::SeqCst);
        }
        pointer
    }
    unsafe fn dealloc(&self, pointer: *mut u8, layout: Layout) {
        System.dealloc(pointer, layout);
        CURRENT.fetch_sub(layout.size(), Ordering::SeqCst);
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// Runs `work` and returns the most heap it held above where it began.
fn peak_of(work: impl FnOnce()) -> u64 {
    let base = CURRENT.load(Ordering::SeqCst);
    PEAK.store(base, Ordering::SeqCst);
    work();
    PEAK.load(Ordering::SeqCst).saturating_sub(base) as u64
}

const WIDTH: u32 = 2048;
const HEIGHT: u32 = 2048;
/// As many threads as the renderer will ever use.
const THREADS: usize = 8;

#[test]
fn a_tiled_render_holds_one_float_copy_of_an_8_bit_picture() {
    let mut store = LayerPixelStore::default();
    store.reset(WIDTH, HEIGHT).unwrap();
    store
        .register_with_id(
            "a",
            image::RgbaImage::from_fn(WIDTH, HEIGHT, |x, y| {
                image::Rgba([x as u8, y as u8, (x ^ y) as u8, 255])
            }),
        )
        .unwrap();
    let mut document = LayerDocument::new(WIDTH, HEIGHT);
    document.precision = DocumentPrecision::LinearSrgbF32;
    document.layers.push(new_layer(
        "l1",
        "Picture",
        LayerContent::Pixel {
            pixel_id: "a".into(),
            width: WIDTH,
            height: HEIGHT,
        },
        "2026-01-01T00:00:00Z",
    ));
    let resolved = store
        .resolve(&document.referenced_pixel_ids(), false)
        .unwrap();

    // One float frame: the conversion, the canvas, or a whole band.
    let frame = u64::from(WIDTH) * u64::from(HEIGHT) * 16;
    // Each thread has at most one tile of its own in flight.
    let tiles = THREADS as u64 * u64::from(DEFAULT_TILE_SIZE).pow(2) * 16;
    // Buffers that do not scale with the picture: thread bookkeeping, the document's clones.
    let slack = 4 * 1024 * 1024;

    let whole = peak_of(|| {
        render_document_tiled_with_threads(
            &document,
            &resolved,
            RenderOptions::default(),
            DEFAULT_TILE_SIZE,
            THREADS,
        )
        .unwrap();
    });
    let streamed = peak_of(|| {
        render_document_streaming(
            &document,
            &resolved,
            RenderOptions::default(),
            DEFAULT_TILE_SIZE,
            THREADS,
            &mut |_, _| Ok(()),
        )
        .unwrap();
    });
    let priced = ResourceEstimate::render(&document, 1.0, 0, frame)
        .unwrap()
        .estimated_peak_bytes;
    println!("one float frame {frame} B; whole render peak {whole} B; streamed peak {streamed} B; estimate {priced} B");

    // The conversion and the canvas.
    assert!(
        whole <= 2 * frame + tiles + slack,
        "a whole-frame render held {whole} B; one conversion and one canvas are {} B",
        2 * frame
    );
    // The conversion and one row of tiles.
    let band = u64::from(WIDTH) * u64::from(DEFAULT_TILE_SIZE) * 16;
    assert!(
        streamed <= frame + band + tiles + slack,
        "a streamed render held {streamed} B; one conversion and one band are {} B",
        frame + band
    );
    assert!(
        whole <= priced,
        "the estimate {priced} B is under {whole} B"
    );
    // A counter that read nothing would pass everything above.
    assert!(
        whole >= 2 * frame && streamed >= frame,
        "nothing was counted"
    );
}
