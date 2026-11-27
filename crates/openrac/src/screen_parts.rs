//! UYA's screen meshes from the user's disc (`rac_formats::hw3d`), for the vendor's frame
//! ([`VendorScreenParts`]; PLAN.md P3.19).

use rac_demo::hud::{ScreenMesh, VendorScreenParts};
use rac_formats::hw3d::Hw3d;

/// Every part as triangles in the game's screen pixels. A vertex on a bone is placed as
/// if its bone were at rest: the poses aren't read, and the vendor's parts have none.
pub fn screen_parts(hw3d: &Hw3d) -> VendorScreenParts {
    VendorScreenParts(
        hw3d.parts
            .iter()
            .map(|part| {
                let triangles = part
                    .quads
                    .iter()
                    .flat_map(|quad| quad.triangles())
                    .map(|corners| {
                        corners.map(|index| part.pixels(&part.vertices[usize::from(index)]))
                    })
                    .collect();
                (part.number, ScreenMesh { triangles })
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use rac_formats::hw3d::{PIXELS_PER_UNIT, Part, Quad, Vertex};

    #[test]
    fn each_quad_becomes_the_two_triangles_the_gs_draws() {
        let vertex = |x: f32, y: f32| Vertex {
            x,
            y,
            bone: -1,
            colour: [0x80; 4],
            uv: [0.0; 2],
        };
        let hw3d = Hw3d {
            version: 3,
            parts: vec![Part {
                number: 0x13,
                scale: 1.0 / PIXELS_PER_UNIT,
                vertices: vec![
                    vertex(0.0, 0.0),
                    vertex(1.0, 0.0),
                    vertex(1.0, 1.0),
                    vertex(0.0, 1.0),
                ],
                quads: vec![Quad {
                    corners: [0, 1, 2, 3],
                    texture: None,
                }],
                bones: 0,
                frames: 0,
                textures: 0,
            }],
        };
        let parts = screen_parts(&hw3d);
        let triangles = &parts.0[&0x13].triangles;
        assert_eq!(triangles.len(), 2);
        let round = |[x, y]: [f32; 2]| [x.round(), y.round()];
        assert_eq!(
            triangles[0].map(round),
            [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]
        );
        assert_eq!(
            triangles[1].map(round),
            [[1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]
        );
    }
}
