//! Saves the map as an image.

use crate::gpu::{GpuMap, MapPainter, SAMPLES, STENCIL_FORMAT};
use eframe::wgpu;
use map_core::Point;
use map_core::view::View;
use std::error::Error;
use std::path::Path;

/// How many times larger than the screen exported images are.
pub const SCALE: u32 = 4;
/// Longer side of an exported map with a border, in pixels.
const WHOLE: f32 = 8000.0;
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;
/// Images are drawn in tiles to stay within the GPU's texture size limit.
const TILE: u32 = 2048;

pub struct Image {
    pub size: [u32; 2],
    pub rgb: Vec<u8>,
}

/// The view and size of an image of a whole area.
pub fn whole([min, max]: [Point; 2]) -> (View, [u32; 2]) {
    let size = [max[0] - min[0], max[1] - min[1]];
    let scale = WHOLE / size[0].max(size[1]);
    let pixels = size.map(|v| (v * scale).round().max(1.0) as u32);
    // The shorter side is rounded, but the scale is that of the longer one.
    let view = View {
        scale,
        ..View::fit_area([min, max], pixels.map(|p| p as f32))
    };
    (view, pixels)
}

/// Draws what `view` shows in an area of `pixels`, enlarged by `scale`.
pub fn render(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    map: &GpuMap,
    view: View,
    pixels: [u32; 2],
    scale: u32,
) -> Result<Image, Box<dyn Error>> {
    let painter = MapPainter::new(device, FORMAT);
    let size = pixels.map(|p| p * scale);
    let pixel_scale = view.scale * scale as f32;
    let mut rgb = vec![0; size[0] as usize * size[1] as usize * 3];
    for top in (0..size[1]).step_by(TILE as usize) {
        for left in (0..size[0]).step_by(TILE as usize) {
            let tile = [TILE.min(size[0] - left), TILE.min(size[1] - top)];
            let offset = |start: u32, tile: u32, whole: u32| {
                (start as f32 + tile as f32 / 2.0 - whole as f32 / 2.0) / pixel_scale
            };
            let tile_view = View {
                center: [
                    view.center[0] + offset(left, tile[0], size[0]),
                    view.center[1] + offset(top, tile[1], size[1]),
                ],
                scale: pixel_scale,
            };
            painter.set_view(queue, tile_view, tile);
            let rgba = render_tile(device, queue, &painter, map, tile)?;
            for (y, row) in rgba.chunks_exact(tile[0] as usize * 4).enumerate() {
                let start = ((top as usize + y) * size[0] as usize + left as usize) * 3;
                for (x, pixel) in row.as_chunks::<4>().0.iter().enumerate() {
                    rgb[start + x * 3..start + x * 3 + 3].copy_from_slice(&pixel[..3]);
                }
            }
        }
    }
    Ok(Image { size, rgb })
}

fn render_tile(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    painter: &MapPainter,
    map: &GpuMap,
    [width, height]: [u32; 2],
) -> Result<Vec<u8>, Box<dyn Error>> {
    let extent = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let texture = |format, samples, usage| {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("export"),
            size: extent,
            mip_level_count: 1,
            sample_count: samples,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
        })
    };
    let drawn = texture(FORMAT, SAMPLES, wgpu::TextureUsages::RENDER_ATTACHMENT);
    let stencil = texture(
        STENCIL_FORMAT,
        SAMPLES,
        wgpu::TextureUsages::RENDER_ATTACHMENT,
    );
    let resolved = texture(
        FORMAT,
        1,
        wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
    );
    let stride = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("export"),
        size: stride as u64 * height as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("export"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &drawn.create_view(&Default::default()),
                depth_slice: None,
                resolve_target: Some(&resolved.create_view(&Default::default())),
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::WHITE),
                    store: wgpu::StoreOp::Discard,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &stencil.create_view(&Default::default()),
                depth_ops: None,
                stencil_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(0),
                    store: wgpu::StoreOp::Discard,
                }),
            }),
            ..Default::default()
        });
        painter.draw(map, &mut pass);
    }
    encoder.copy_texture_to_buffer(
        resolved.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        extent,
    );
    queue.submit([encoder.finish()]);

    let (sender, receiver) = std::sync::mpsc::channel();
    buffer.map_async(wgpu::MapMode::Read, .., move |result| {
        let _ = sender.send(result);
    });
    device.poll(wgpu::PollType::wait_indefinitely())?;
    receiver.recv()??;
    let data = buffer.get_mapped_range(..)?;
    let mut rgba = Vec::with_capacity((width * height * 4) as usize);
    for row in data.chunks_exact(stride as usize) {
        rgba.extend_from_slice(&row[..width as usize * 4]);
    }
    Ok(rgba)
}

pub fn save(image: &Image, path: &Path) -> Result<(), Box<dyn Error>> {
    let file = std::io::BufWriter::new(std::fs::File::create(path)?);
    let mut encoder = png::Encoder::new(file, image.size[0], image.size[1]);
    encoder.set_color(png::ColorType::Rgb);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header()?;
    writer.write_image_data(&image.rgb)?;
    writer.finish()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gpu::GpuMeshes;
    use crate::mesh::MapMesh;
    use map_core::document::{
        BorderStyle, CountryColor, Document, MAP_SIZE, RoadStyle, Shape, Style,
    };
    use std::sync::LazyLock;

    /// Shared, because some drivers hang when several are opened at once.
    static GPU: LazyLock<(wgpu::Device, wgpu::Queue)> = LazyLock::new(|| {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = pollster::block_on(instance.request_adapter(&Default::default()))
            .expect("a GPU is available");
        pollster::block_on(adapter.request_device(&Default::default()))
            .expect("the GPU can be used")
    });

    fn draw(map: &Document, pixels: [u32; 2], scale: u32) -> Image {
        let (device, queue) = &*GPU;
        let mut mesh = MapMesh::default();
        mesh.update(map.objects());
        let gpu_map = GpuMeshes::new(device).update(device, &mesh);
        let view = View::fit(MAP_SIZE, pixels.map(|p| p as f32));
        render(device, queue, &gpu_map, view, pixels, scale).expect("the map can be drawn")
    }

    fn export(pixels: [u32; 2], scale: u32) -> Image {
        draw(&Document::demo(), pixels, scale)
    }

    fn circle(center: Point, radius: f32) -> Vec<Point> {
        (0..16)
            .map(|i| {
                let a = i as f32 / 16.0 * std::f32::consts::TAU;
                [center[0] + radius * a.cos(), center[1] + radius * a.sin()]
            })
            .collect()
    }

    /// The darkest and lightest red on a line across a map drawn with one
    /// pixel per unit. Ink is below 100, water about 190 and land about 236.
    fn reds(map: &Document, from: Point, to: Point) -> (u8, u8) {
        let image = draw(map, MAP_SIZE.map(|v| v as u32), 1);
        let reds: Vec<u8> = (0..=1000)
            .map(|i| {
                let t = i as f32 / 1000.0;
                let [x, y] = std::array::from_fn(|k| (from[k] + (to[k] - from[k]) * t) as usize);
                image.rgb[(y * MAP_SIZE[0] as usize + x) * 3]
            })
            .collect();
        (*reds.iter().min().unwrap(), *reds.iter().max().unwrap())
    }

    #[test]
    fn overlapping_land_is_joined() {
        let mut map = Document::default();
        map.add(Shape::Land, &circle([800.0, 700.0], 200.0), 0.0);
        map.add(Shape::Land, &circle([1100.0, 700.0], 200.0), 0.0);
        let (darkest, _) = reds(&map, [640.0, 700.0], [1260.0, 700.0]);
        assert!(darkest > 205, "{darkest}");
        // There is still a coast around both.
        assert!(reds(&map, [500.0, 700.0], [800.0, 700.0]).0 < 100);
        assert!(reds(&map, [1100.0, 700.0], [1400.0, 700.0]).0 < 100);
    }

    #[test]
    fn water_is_joined() {
        let mut map = Document::default();
        map.add(Shape::Land, &circle([1000.0, 700.0], 600.0), 0.0);
        map.add(Shape::Lake, &circle([900.0, 500.0], 100.0), 0.0);
        map.add(Shape::Lake, &circle([1050.0, 500.0], 100.0), 0.0);
        // From land, through a lake and land, into the sea.
        map.add(Shape::River, &[[950.0, 200.0], [950.0, 1380.0]], 0.0);
        let across_lakes = reds(&map, [820.0, 500.0], [1130.0, 500.0]);
        assert!(
            across_lakes.0 > 160 && across_lakes.1 < 215,
            "{across_lakes:?}"
        );
        let down_river = reds(&map, [950.0, 420.0], [950.0, 1370.0]);
        assert!(down_river.0 > 160 && down_river.1 < 215, "{down_river:?}");
        // The shore and the river's banks are drawn, but not in the sea.
        assert!(reds(&map, [760.0, 500.0], [840.0, 500.0]).0 < 100);
        assert!(reds(&map, [900.0, 1000.0], [1000.0, 1000.0]).0 < 100);
        assert!(reds(&map, [900.0, 1365.0], [1000.0, 1365.0]).0 > 160);
    }

    const PAPER: [u32; 2] = [2000, 1400];

    fn place(map: &mut Document, style: Style, at: Point) {
        let place = Shape::Place {
            style,
            name: String::new(),
            name_offset: [0.0; 2],
        };
        map.add(place, &[at], 1.0);
    }

    fn red(image: &Image, x: usize, y: usize) -> u8 {
        image.rgb[(y * image.size[0] as usize + x) * 3]
    }

    /// The colors where a symbol at (1000, 700) is, down its middle.
    fn symbol_column(map: &Document) -> Vec<u8> {
        let image = draw(map, PAPER, 1);
        (660..698)
            .flat_map(|y| (990..1010).map(move |x| (x, y)))
            .map(|(x, y)| red(&image, x, y))
            .collect()
    }

    #[test]
    fn places_are_in_front_of_trees() {
        let mut alone = Document::default();
        alone.add(Shape::Land, &circle([1000.0, 700.0], 500.0), 0.0);
        place(&mut alone, Style::Castle, [1000.0, 700.0]);
        let mut in_forest = Document::default();
        place(&mut in_forest, Style::Castle, [1000.0, 700.0]);
        in_forest.add(Shape::Land, &circle([1000.0, 700.0], 500.0), 0.0);
        in_forest.add(Shape::Forest, &circle([1000.0, 700.0], 200.0), 0.0);
        assert!(symbol_column(&alone) == symbol_column(&in_forest));
    }

    #[test]
    fn lower_places_are_in_front() {
        let map = |places: &[Point]| {
            let mut map = Document::default();
            map.add(Shape::Land, &circle([1000.0, 700.0], 500.0), 0.0);
            places
                .iter()
                .for_each(|&at| place(&mut map, Style::Castle, at));
            symbol_column(&map)
        };
        let (lower, higher) = ([1000.0, 700.0], [1006.0, 680.0]);
        let alone = map(&[lower]);
        assert!(map(&[higher]) != alone);
        assert!(map(&[higher, lower]) == alone);
        assert!(map(&[lower, higher]) == alone);
    }

    fn road(map: &mut Document, style: RoadStyle, points: &[Point]) {
        map.add(Shape::Road { style }, points, 0.0);
    }

    #[test]
    fn crossing_roads_are_joined() {
        let mut map = Document::default();
        map.add(Shape::Land, &circle([1000.0, 700.0], 500.0), 0.0);
        road(
            &mut map,
            RoadStyle::Road,
            &[[800.0, 700.0], [1200.0, 700.0]],
        );
        road(
            &mut map,
            RoadStyle::Road,
            &[[1000.0, 500.0], [1000.0, 900.0]],
        );
        assert!(reds(&map, [850.0, 700.0], [1150.0, 700.0]).0 > 170);
        assert!(reds(&map, [1000.0, 550.0], [1000.0, 850.0]).0 > 170);
        // Each still has edges.
        assert!(reds(&map, [900.0, 680.0], [900.0, 720.0]).0 < 120);
    }

    #[test]
    fn trails_are_dashed_and_ford_rivers() {
        let mut map = Document::default();
        map.add(Shape::Land, &circle([1000.0, 700.0], 600.0), 0.0);
        road(
            &mut map,
            RoadStyle::Trail,
            &[[800.0, 700.0], [1200.0, 700.0]],
        );
        let (darkest, lightest) = reds(&map, [850.0, 700.0], [950.0, 700.0]);
        assert!(darkest < 100 && lightest > 190, "{darkest} {lightest}");
        // Only water in the middle of a wide river.
        map.add(Shape::River, &[[1000.0, 200.0], [1000.0, 1250.0]], 0.0);
        let (darkest, lightest) = reds(&map, [998.0, 690.0], [1002.0, 710.0]);
        assert!(darkest > 160 && lightest < 215, "{darkest} {lightest}");
        // A road has a bridge there instead.
        road(
            &mut map,
            RoadStyle::Road,
            &[[800.0, 800.0], [1200.0, 800.0]],
        );
        assert!(reds(&map, [1000.0, 780.0], [1000.0, 820.0]).0 < 110);
        assert!(reds(&map, [994.0, 800.0], [1006.0, 800.0]).1 > 215);
    }

    #[test]
    fn lower_symbols_of_any_kind_are_in_front() {
        let map = |symbols: &[(Shape, f32)]| {
            let mut map = Document::default();
            map.add(Shape::Land, &circle([1000.0, 700.0], 500.0), 0.0);
            for (shape, y) in symbols {
                let tiny = [[1000.0, *y], [1000.1, *y], [1000.0, y + 0.1]];
                map.add(shape.clone(), &tiny, 0.0);
            }
            symbol_column(&map)
        };
        let alone = map(&[(Shape::Mountains, 700.0)]);
        let (mountain, behind) = ((Shape::Mountains, 700.0), (Shape::Forest, 692.0));
        assert!(map(std::slice::from_ref(&behind)) != map(&[]));
        assert!(map(&[mountain.clone(), behind.clone()]) == alone);
        assert!(map(&[behind, mountain.clone()]) == alone);
        assert!(map(&[mountain, (Shape::Forest, 702.0)]) != alone);
    }

    /// Enough points that smoothing keeps the sides straight.
    fn rectangle(min: Point, max: Point) -> Vec<Point> {
        let corners = [min, [max[0], min[1]], max, [min[0], max[1]]];
        (0..80)
            .map(|i| {
                let (a, b) = (corners[i / 20], corners[(i / 20 + 1) % 4]);
                let t = (i % 20) as f32 / 20.0;
                std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
            })
            .collect()
    }

    fn country(map: &mut Document, outline: &[Point], color: CountryColor) {
        let id = map.add_country(outline, 0.0);
        let mut object = map.get(id).unwrap().as_ref().clone();
        if let Shape::Country { color: c, .. } = &mut object.shape {
            *c = color;
        }
        map.replace(object);
    }

    fn rgb(image: &Image, x: usize, y: usize) -> [u8; 3] {
        let start = (y * image.size[0] as usize + x) * 3;
        std::array::from_fn(|k| image.rgb[start + k])
    }

    /// Whether one color is another multiplied by a country's color.
    fn is_washed(plain: [u8; 3], now: [u8; 3], color: CountryColor) -> bool {
        let wash = crate::mesh::wash(color);
        (0..3).all(|k| {
            let expected = plain[k] as f32 * wash[k] as f32 / 255.0;
            (expected - now[k] as f32).abs() <= 2.0
        })
    }

    #[test]
    fn countries_color_only_their_land() {
        let mut map = Document::default();
        map.add(Shape::Land, &circle([1000.0, 700.0], 400.0), 0.0);
        map.add(Shape::Lake, &circle([1000.0, 600.0], 60.0), 0.0);
        map.add(Shape::River, &[[900.0, 500.0], [900.0, 1250.0]], 0.0);
        let plain = draw(&map, PAPER, 1);
        // From beyond the coast on the left to the middle of the land.
        country(
            &mut map,
            &rectangle([300.0, 200.0], [1100.0, 1300.0]),
            CountryColor::Red,
        );
        let washed = draw(&map, PAPER, 1);
        for (x, y) in [(800, 700), (950, 750), (700, 720)] {
            let (before, after) = (rgb(&plain, x, y), rgb(&washed, x, y));
            assert!(is_washed(before, after, CountryColor::Red), "{x} {y}");
        }
        // Sea, lake, river and other land keep their color.
        for (x, y) in [(400, 700), (500, 500), (1000, 600), (900, 900), (1200, 700)] {
            assert_eq!(rgb(&plain, x, y), rgb(&washed, x, y), "{x} {y}");
        }
        // The coast's ink stays dark.
        let coast = |image: &Image| (580..620).map(|x| red(image, x, 700)).min().unwrap();
        assert!(coast(&plain) < 100 && coast(&washed) <= coast(&plain));
    }

    #[test]
    fn the_front_country_has_shared_land() {
        let mut plain = Document::default();
        plain.add(Shape::Land, &circle([1000.0, 700.0], 600.0), 0.0);
        let before = draw(&plain, PAPER, 1);
        let map = |first_in_front: bool| {
            let mut map = Document::default();
            map.add(Shape::Land, &circle([1000.0, 700.0], 600.0), 0.0);
            let left = rectangle([700.0, 400.0], [1300.0, 1000.0]);
            country(&mut map, &left, CountryColor::Green);
            let first = map.objects()[1].id;
            let right = rectangle([900.0, 400.0], [1500.0, 1000.0]);
            country(&mut map, &right, CountryColor::Violet);
            if first_in_front {
                map.bring_to_front(first);
            }
            draw(&map, PAPER, 1)
        };
        for (first_in_front, front, hidden, shown) in [
            (false, CountryColor::Violet, 1300, 900),
            (true, CountryColor::Green, 900, 1300),
        ] {
            let image = map(first_in_front);
            let (plain, washed) = (rgb(&before, 1100, 700), rgb(&image, 1100, 700));
            assert!(is_washed(plain, washed, front));
            // Borders around it, but not the one behind it.
            let darkest = |x: usize| {
                (550..850)
                    .flat_map(|y| (x - 4..x + 4).map(move |x| (x, y)))
                    .map(|(x, y)| red(&image, x, y))
                    .min()
                    .unwrap()
            };
            assert!(darkest(shown) < 90, "{}", darkest(shown));
            assert!(darkest(hidden) > 120, "{}", darkest(hidden));
        }
    }

    #[test]
    fn borders_are_only_on_land() {
        let mut map = Document::default();
        map.add(Shape::Land, &circle([1000.0, 700.0], 400.0), 0.0);
        let plain = draw(&map, PAPER, 1);
        country(
            &mut map,
            &rectangle([300.0, 200.0], [1000.0, 1300.0]),
            CountryColor::Red,
        );
        let image = draw(&map, PAPER, 1);
        // Nothing has changed at sea.
        for y in (0..1400).step_by(3) {
            for x in (0..2000).step_by(3) {
                if map_core::geometry::distance([x as f32, y as f32], [1000.0, 700.0]) > 430.0 {
                    assert_eq!(rgb(&plain, x, y), rgb(&image, x, y), "{x} {y}");
                }
            }
        }
        // The border inland has dashes and gaps.
        let column: Vec<u8> = (500..900)
            .map(|y| (990..1010).map(|x| red(&image, x, y)).min().unwrap())
            .collect();
        let dark = column.iter().filter(|&&v| v < 90).count();
        assert!(dark > 150 && dark < 350, "{dark}");
    }

    #[test]
    fn country_names_are_in_front_and_not_colored() {
        let outline = rectangle([700.0, 400.0], [1300.0, 1000.0]);
        let base = || {
            let mut map = Document::default();
            map.add(Shape::Land, &circle([1000.0, 700.0], 600.0), 0.0);
            map.add(Shape::Forest, &outline, 0.0);
            map
        };
        let (text, size) = ("Ill".to_owned(), 140.0);
        let mut named = base();
        country(&mut named, &outline, CountryColor::Teal);
        let mut object = named.objects()[2].as_ref().clone();
        if let Shape::Country {
            name,
            size: s,
            name_offset,
            ..
        } = &mut object.shape
        {
            (*name, *s, *name_offset) = (text.clone(), size, [300.0, 300.0]);
        }
        named.replace(object);
        // The same letters, without a country.
        let mut labeled = base();
        let label = Shape::Label {
            text,
            size,
            tracking: size * 0.3,
        };
        labeled.add(label, &[[999.0, 700.0], [1001.0, 700.0]], 1.0);

        let (base, named, labeled) = (
            draw(&base(), PAPER, 1),
            draw(&named, PAPER, 1),
            draw(&labeled, PAPER, 1),
        );
        let (mut letters, mut same) = (0, 0);
        for y in 580..760 {
            for x in 850..1150 {
                if rgb(&base, x, y) != rgb(&labeled, x, y) {
                    letters += 1;
                    same += (rgb(&named, x, y) == rgb(&labeled, x, y)) as usize;
                }
            }
        }
        // All but the smooth edges.
        assert!(
            letters > 3000 && same > letters * 8 / 10,
            "{same} of {letters}"
        );
    }

    #[test]
    fn blank_labels_are_not_exported() {
        let mut map = Document::default();
        map.add(Shape::Land, &circle([1000.0, 700.0], 500.0), 0.0);
        let without = draw(&map, PAPER, 1);
        for text in ["", "  "] {
            let label = Shape::Label {
                text: text.to_owned(),
                size: 60.0,
                tracking: 2.0,
            };
            map.add(label, &[[700.0, 700.0], [1300.0, 700.0]], 1.0);
        }
        assert!(draw(&map, PAPER, 1).rgb == without.rgb);
    }

    #[test]
    fn lettering_stands_out() {
        let map = |forest: bool| {
            let mut map = Document::default();
            map.add(Shape::Land, &circle([1000.0, 700.0], 500.0), 0.0);
            if forest {
                map.add(Shape::Forest, &circle([1000.0, 700.0], 400.0), 0.0);
            }
            let label = Shape::Label {
                text: "millimeter".to_owned(),
                size: 100.0,
                // Letters overlap each other's edges.
                tracking: -3.0,
            };
            map.add(label, &[[700.0, 700.0], [1300.0, 700.0]], 1.0);
            draw(&map, PAPER, 1)
        };
        let (plain, crowded) = (map(false), map(true));
        let (mut ink, mut edge) = (0, 0);
        for y in 600..750 {
            for x in 700..1300 {
                if red(&plain, x, y) < 70 {
                    ink += 1;
                    assert!(red(&crowded, x, y) < 90, "ink is covered at {x}, {y}");
                } else if [x - 3, x + 3].iter().any(|&x| red(&plain, x, y) < 70)
                    && red(&plain, x, y) > 200
                {
                    edge += 1;
                    assert!(red(&crowded, x, y) > 195, "no edge at {x}, {y}");
                }
            }
        }
        assert!(ink > 1000 && edge > 500, "{ink} {edge}");
    }

    #[test]
    fn reopened_maps_look_identical() {
        use map_core::{
            document::Kind,
            editor::{Editor, Tool},
            file,
        };
        let mut editor = Editor::default();
        for (kind, center, radius) in [
            (Kind::Land, [1000.0, 700.0], 500.0),
            (Kind::Lake, [800.0, 600.0], 100.0),
            (Kind::Forest, [1200.0, 800.0], 150.0),
            (Kind::River, [1000.0, 700.0], 250.0),
        ] {
            editor.set_tool(Tool::Draw(kind));
            editor.press([center[0] + radius, center[1]], 0.5);
            for p in circle(center, radius) {
                editor.drag(p, 0.5);
            }
            editor.release(0.5);
        }
        assert_eq!(editor.document().objects().len(), 4);
        let path =
            std::env::temp_dir().join(format!("mapmaker-look-{}.mapmaker", std::process::id()));
        file::save(editor.document(), &path).unwrap();
        let reopened = file::load(&path);
        std::fs::remove_file(&path).unwrap();
        let pixels = [1000, 700];
        let before = draw(editor.document(), pixels, 2);
        assert!(before.rgb == draw(&reopened.unwrap(), pixels, 2).rgb);
    }

    #[test]
    fn export_is_four_times_larger_and_matches() {
        let pixels = [701, 467];
        let (small, large) = (export(pixels, 1), export(pixels, SCALE));
        // More than one tile wide, with a partial tile.
        assert_eq!(large.size, [2804, 1868]);
        assert_eq!(large.rgb.len(), 2804 * 1868 * 3);

        // Scaled back down, it is the same picture apart from edge smoothing.
        let mut difference = 0u64;
        for y in 0..pixels[1] as usize {
            for x in 0..pixels[0] as usize {
                for c in 0..3 {
                    let mut sum = 0u32;
                    for k in 0..16 {
                        let (px, py) = (x * 4 + k % 4, y * 4 + k / 4);
                        sum += large.rgb[(py * 2804 + px) * 3 + c] as u32;
                    }
                    let shown = small.rgb[(y * pixels[0] as usize + x) * 3 + c];
                    difference += (sum / 16).abs_diff(shown as u32) as u64;
                }
            }
        }
        let average = difference as f64 / small.rgb.len() as f64;
        assert!(average < 2.0, "average difference {average}");
    }

    #[test]
    fn exports_are_repeatable() {
        assert!(export([300, 200], 2).rgb == export([300, 200], 2).rgb);
    }

    #[test]
    fn unwritable_path_is_an_error() {
        let image = Image {
            size: [1, 1],
            rgb: vec![0; 3],
        };
        assert!(save(&image, Path::new("no/such/folder/map.png")).is_err());
    }

    fn border(map: &mut Document, style: BorderStyle) {
        let corners = [[400.0, 300.0], [1600.0, 1100.0]];
        map.add(Shape::Border { style }, &corners, 1.0);
    }

    #[test]
    fn whole_maps_are_exported() {
        let (device, queue) = &*GPU;
        let mut map = Document::default();
        map.add(Shape::Land, &circle([1000.0, 700.0], 900.0), 0.0);
        border(&mut map, BorderStyle::Lines);
        let mut mesh = MapMesh::default();
        mesh.update(map.objects());
        let gpu_map = GpuMeshes::new(device).update(device, &mesh);
        let area = map.border().unwrap().border_outside().unwrap();
        let (view, pixels) = whole(area);
        // 1300 x 900 map units.
        assert_eq!(pixels, [8000, 5538]);
        let image = render(device, queue, &gpu_map, view, pixels, 1).unwrap();
        assert_eq!(image.size, pixels);
        // Parchment at the edges, the border's thick line, then land.
        let scale = view.scale;
        let at = |units: f32| (units * scale) as usize;
        for (x, y) in [(2, 2), (7997, 5535)] {
            assert!(red(&image, x, y) > 180);
        }
        for (x, y) in [
            (38.0, 400.0),
            (600.0, 38.0),
            (1262.0, 400.0),
            (600.0, 862.0),
        ] {
            assert!(red(&image, at(x), at(y)) < 110, "{x} {y}");
        }
        assert!(red(&image, 4000, 2769) > 200);

        let tall = whole([[0.0, 0.0], [300.0, 1200.0]]);
        assert_eq!(tall.1, [2000, 8000]);
        assert_eq!(tall.0.center, [150.0, 600.0]);
    }

    fn label(map: &mut Document, text: &str, at: Point) {
        let label = Shape::Label {
            text: text.to_owned(),
            size: 80.0,
            tracking: 4.0,
        };
        map.add(label, &[[at[0] - 1.0, at[1]], [at[0] + 1.0, at[1]]], 1.0);
    }

    #[test]
    fn borders_hide_what_is_outside() {
        let mut crowded = Document::default();
        crowded.add(Shape::Land, &circle([1000.0, 700.0], 900.0), 0.0);
        crowded.add(Shape::Forest, &circle([400.0, 700.0], 200.0), 0.0);
        label(
            &mut crowded,
            "A long label across the edge",
            [1600.0, 700.0],
        );
        let plain = draw(&crowded, PAPER, 1);
        for style in BorderStyle::ALL {
            border(&mut crowded, style);
            let mut empty = Document::default();
            border(&mut empty, style);
            let (shown, bare) = (draw(&crowded, PAPER, 1), draw(&empty, PAPER, 1));
            let width = map_core::document::BORDER_WIDTH as usize;
            let mut ink = 0;
            for y in 0..1400 {
                for x in 0..2000 {
                    let inside = (404..1596).contains(&x) && (304..1096).contains(&y);
                    let outside = !(398..1602).contains(&x) || !(298..1102).contains(&y);
                    // Corners may reach a little inside.
                    let corner = !(440..1560).contains(&x) && !(340..1060).contains(&y);
                    if inside && !corner {
                        assert_eq!(rgb(&shown, x, y), rgb(&plain, x, y), "{style:?} {x} {y}");
                    } else if outside {
                        assert_eq!(rgb(&shown, x, y), rgb(&bare, x, y), "{style:?} {x} {y}");
                        let beyond = !(400 - width..1600 + width).contains(&x)
                            || !(300 - width..1100 + width).contains(&y);
                        let dark = red(&shown, x, y) < 130;
                        assert!(!(beyond && dark), "{style:?} {x} {y}");
                        ink += dark as usize;
                    }
                }
            }
            assert!(ink > 10_000, "{style:?} {ink}");
            let id = crowded.objects().last().unwrap().id;
            crowded.remove(id);
        }
    }

    #[test]
    fn compass_roses_are_behind_places_and_lettering() {
        let land = || {
            let mut map = Document::default();
            map.add(Shape::Land, &circle([1000.0, 700.0], 600.0), 0.0);
            map
        };
        let compass = |map: &mut Document| {
            map.add(Shape::Compass { size: 400.0 }, &[[1000.0, 700.0]], 1.0);
        };
        // Countries do not color it.
        let area = rectangle([700.0, 400.0], [1300.0, 1000.0]);
        let mut plain = land();
        compass(&mut plain);
        let mut washed = land();
        compass(&mut washed);
        country(&mut washed, &area, CountryColor::Blue);
        let (plain, washed) = (draw(&plain, PAPER, 1), draw(&washed, PAPER, 1));
        for y in 640..760 {
            for x in 940..1060 {
                assert_eq!(rgb(&plain, x, y), rgb(&washed, x, y), "{x} {y}");
            }
        }
        // Places and letters cover it.
        let count_same = |add: &dyn Fn(&mut Document)| {
            let images = [false, true].map(|behind| {
                let mut map = land();
                add(&mut map);
                if behind {
                    compass(&mut map);
                }
                symbol_column(&map)
            });
            let pairs = images[0].iter().zip(&images[1]);
            (pairs.filter(|(a, b)| a == b).count(), images[0].len())
        };
        let (same, all) = count_same(&|map| place(map, Style::Castle, [1000.0, 700.0]));
        assert!(same * 10 > all * 9, "{same} of {all}");
        let (bare, _) = count_same(&|_| ());
        let (lettered, _) = count_same(&|map| label(map, "MMM", [1000.0, 700.0]));
        assert!(lettered > bare + 100, "{lettered} {bare}");
    }

    #[test]
    fn titles_hide_lettering() {
        for text in ["", "Oz", "The Wonderful Land of Oz"] {
            let map = |labeled: bool| {
                let mut map = Document::default();
                let text = text.to_owned();
                map.add(Shape::Title { text, size: 80.0 }, &[[1000.0, 700.0]], 1.0);
                if labeled {
                    label(&mut map, "IIII", [1000.0, 720.0]);
                }
                let panel = map.objects()[0].title_panel().unwrap();
                (draw(&map, PAPER, 1), panel)
            };
            let ((alone, [min, max]), (covering, _)) = (map(false), map(true));
            for y in min[1] as usize..max[1] as usize {
                for x in min[0] as usize..max[0] as usize {
                    assert_eq!(rgb(&alone, x, y), rgb(&covering, x, y), "{text} {x} {y}");
                }
            }
        }
    }
}
