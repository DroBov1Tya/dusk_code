//! The honeycomb of one file: its nodes as hexagonal cells packed around the middle,
//! and the files it reaches as smaller clusters on a ring around it. Pure and
//! deterministic: the same nodes give the same picture, with no simulation to settle.
//!
//! The rule. Cells fill a hexagonal spiral from the middle outward. A node that reaches
//! another file takes the free cell farthest toward that file's cluster, so its edge is
//! short and crosses little; the rest fill from the middle, leaves first, then nodes that
//! call only inside the file, each ordered by `group` so one kind stands together. The
//! clusters stand on one ring, the one with the most edges at the right and the others
//! clockwise by edge count, far enough out that no two touch.

use std::f32::consts::TAU;

use super::Reach;

/// The clusters one picture holds; a client folds the rest into its list.
pub const MAX_SATELLITES: usize = 12;

/// A point of the picture; the middle of the focused file is the origin, `y` grows down.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    fn length(self) -> f32 {
        self.x.hypot(self.y)
    }
}

/// A node of the focused file, as the layout needs it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cell {
    pub reach: Reach,
    /// Cells of one group stand together; a client gives a kind's place in its legend.
    pub group: u8,
    /// The satellite most of its edges lead to, by index; none when it reaches none.
    pub toward: Option<usize>,
}

/// A file the focused one reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Satellite {
    /// The nodes touched there; a file reached as a whole is one cell.
    pub cells: usize,
    /// Edges that lead to it.
    pub edges: usize,
}

/// A satellite as placed.
#[derive(Debug, Clone, PartialEq)]
pub struct Cluster {
    pub center: Point,
    /// The circle that holds its cells.
    pub radius: f32,
    /// The middles of its cells, in the order of the satellite's nodes.
    pub cells: Vec<Point>,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Honeycomb {
    /// The middle of each cell, in the order of the input.
    pub cells: Vec<Point>,
    /// The circle that holds the focused file's cells.
    pub radius: f32,
    /// In the order of the input.
    pub satellites: Vec<Cluster>,
    /// The corners of the box that holds everything.
    pub min: Point,
    pub max: Point,
}

/// Places `cells` with hexagons of `size` (middle to corner) and `satellites` with
/// hexagons of `small`.
pub fn honeycomb(cells: &[Cell], satellites: &[Satellite], size: f32, small: f32) -> Honeycomb {
    let slots = spiral(cells.len(), size);
    let radius = blob_radius(&slots, size);
    let clusters: Vec<(Vec<Point>, f32)> = satellites
        .iter()
        .map(|satellite| {
            let slots = centred(spiral(satellite.cells.max(1), small));
            let radius = blob_radius(&slots, small);
            (slots, radius)
        })
        .collect();
    let angles = angles(satellites);
    let ring = ring(radius, size, &clusters, &angles);
    let centers: Vec<Point> = angles
        .iter()
        .map(|angle| Point {
            x: ring * angle.cos(),
            y: ring * angle.sin(),
        })
        .collect();
    let placed = assign(cells, &slots, &centers, satellites);
    let satellites: Vec<Cluster> = clusters
        .into_iter()
        .zip(&centers)
        .map(|((slots, radius), center)| Cluster {
            center: *center,
            radius,
            cells: slots
                .into_iter()
                .map(|slot| Point {
                    x: center.x + slot.x,
                    y: center.y + slot.y,
                })
                .collect(),
        })
        .collect();
    let mut min = Point {
        x: -radius,
        y: -radius,
    };
    let mut max = Point {
        x: radius,
        y: radius,
    };
    for cluster in &satellites {
        min.x = min.x.min(cluster.center.x - cluster.radius);
        min.y = min.y.min(cluster.center.y - cluster.radius);
        max.x = max.x.max(cluster.center.x + cluster.radius);
        max.y = max.y.max(cluster.center.y + cluster.radius);
    }
    Honeycomb {
        cells: placed,
        radius,
        satellites,
        min,
        max,
    }
}

/// The six corners of a pointy-top hexagon of `size` around `center`, clockwise from
/// the top.
pub fn hexagon(center: Point, size: f32) -> [Point; 6] {
    let mut corners = [Point::default(); 6];
    for (index, corner) in corners.iter_mut().enumerate() {
        let angle = TAU * index as f32 / 6. - TAU / 4.;
        *corner = Point {
            x: center.x + size * angle.cos(),
            y: center.y + size * angle.sin(),
        };
    }
    corners
}

/// The middles of `count` hexagons of `size` in a spiral from the origin: the middle
/// one, then ring after ring.
fn spiral(count: usize, size: f32) -> Vec<Point> {
    // Axial steps around a ring, starting from its right-hand corner.
    const STEPS: [(i32, i32); 6] = [(-1, 1), (-1, 0), (0, -1), (1, -1), (1, 0), (0, 1)];
    let mut slots = Vec::with_capacity(count);
    let mut push = |q: i32, r: i32| {
        slots.push(Point {
            x: size * 3f32.sqrt() * (q as f32 + r as f32 / 2.),
            y: size * 1.5 * r as f32,
        });
    };
    if count > 0 {
        push(0, 0);
    }
    let mut ring = 1;
    let mut placed = 1;
    while placed < count {
        let (mut q, mut r) = (ring, 0);
        for (dq, dr) in STEPS {
            for _ in 0..ring {
                if placed < count {
                    push(q, r);
                    placed += 1;
                }
                q += dq;
                r += dr;
            }
        }
        ring += 1;
    }
    slots
}

/// `slots` moved so the middle of their box is the origin: a cluster of two cells
/// stands evenly about its place, and its circle is no wider than it must be.
fn centred(mut slots: Vec<Point>) -> Vec<Point> {
    let (mut low, mut high) = (Point::default(), Point::default());
    for slot in &slots {
        low = Point {
            x: low.x.min(slot.x),
            y: low.y.min(slot.y),
        };
        high = Point {
            x: high.x.max(slot.x),
            y: high.y.max(slot.y),
        };
    }
    for slot in &mut slots {
        slot.x -= (low.x + high.x) / 2.;
        slot.y -= (low.y + high.y) / 2.;
    }
    slots
}

fn blob_radius(slots: &[Point], size: f32) -> f32 {
    slots.iter().map(|slot| slot.length()).fold(0., f32::max) + size
}

/// The angle of each satellite, in the order of the input: the one with the most edges
/// at 0 (the right), the rest clockwise by edge count, evenly apart.
fn angles(satellites: &[Satellite]) -> Vec<f32> {
    let mut order: Vec<usize> = (0..satellites.len()).collect();
    order.sort_by_key(|&index| (std::cmp::Reverse(satellites[index].edges), index));
    let mut angles = vec![0.; satellites.len()];
    for (rank, index) in order.into_iter().enumerate() {
        angles[index] = TAU * rank as f32 / satellites.len() as f32;
    }
    angles
}

/// How far from the middle the clusters stand: clear of the focused file, and of each
/// other along the ring.
fn ring(radius: f32, size: f32, clusters: &[(Vec<Point>, f32)], angles: &[f32]) -> f32 {
    let gap = size * 1.5;
    let widest = clusters
        .iter()
        .map(|(_, radius)| *radius)
        .fold(0., f32::max);
    let mut ring = radius + gap + widest;
    if clusters.len() > 1 {
        // Neighbours on the ring are the angle of one step apart.
        let mut order: Vec<usize> = (0..clusters.len()).collect();
        order.sort_by(|a, b| angles[*a].total_cmp(&angles[*b]));
        let step = TAU / clusters.len() as f32;
        for (at, index) in order.iter().enumerate() {
            let next = order[(at + 1) % order.len()];
            let apart = clusters[*index].1 + clusters[next].1 + size * 0.6;
            ring = ring.max(apart / (2. * (step / 2.).sin()));
        }
    }
    ring
}

/// Which slot each cell takes.
fn assign(
    cells: &[Cell],
    slots: &[Point],
    centers: &[Point],
    satellites: &[Satellite],
) -> Vec<Point> {
    let mut free = vec![true; slots.len()];
    let mut placed = vec![Point::default(); cells.len()];
    // Cells that reach out first, those of the busiest satellite before the others.
    let mut outward: Vec<usize> = (0..cells.len())
        .filter(|&index| cells[index].reach == Reach::Out)
        .collect();
    outward.sort_by_key(|&index| {
        let edges = cells[index]
            .toward
            .and_then(|satellite| satellites.get(satellite))
            .map_or(0, |satellite| satellite.edges);
        (std::cmp::Reverse(edges), cells[index].toward, index)
    });
    for index in outward {
        let toward = cells[index]
            .toward
            .and_then(|satellite| centers.get(satellite))
            .copied();
        let mut best: Option<(usize, f32)> = None;
        for (slot, point) in slots.iter().enumerate() {
            if !free[slot] {
                continue;
            }
            // Toward the satellite; with none, just the rim.
            let score = match toward {
                Some(center) if center.length() > 0. => {
                    (point.x * center.x + point.y * center.y) / center.length()
                }
                _ => point.length(),
            };
            if best.is_none_or(|(_, top)| score > top + 0.01) {
                best = Some((slot, score));
            }
        }
        if let Some((slot, _)) = best {
            free[slot] = false;
            placed[index] = slots[slot];
        }
    }
    let mut inner: Vec<usize> = (0..cells.len())
        .filter(|&index| cells[index].reach != Reach::Out)
        .collect();
    inner.sort_by_key(|&index| (cells[index].reach, cells[index].group, index));
    // Nearest the middle first; the spiral's order breaks a tie.
    let mut open: Vec<usize> = (0..slots.len()).filter(|&slot| free[slot]).collect();
    open.sort_by(|a, b| slots[*a].length().total_cmp(&slots[*b].length()));
    let mut open = open.into_iter();
    for index in inner {
        if let Some(slot) = open.next() {
            placed[index] = slots[slot];
        }
    }
    placed
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(reach: Reach, toward: Option<usize>) -> Cell {
        Cell {
            reach,
            group: 0,
            toward,
        }
    }

    fn apart(a: Point, b: Point) -> f32 {
        (a.x - b.x).hypot(a.y - b.y)
    }

    /// A file of 3 nodes that reach the first satellite, 2 that reach the second, 4
    /// local and 9 leaves.
    fn sample() -> (Vec<Cell>, Vec<Satellite>) {
        let mut cells = Vec::new();
        for index in 0..18 {
            cells.push(match index {
                1 | 7 | 12 => cell(Reach::Out, Some(0)),
                3 | 16 => cell(Reach::Out, Some(1)),
                0 | 5 | 9 | 14 => cell(Reach::Local, None),
                _ => cell(Reach::Leaf, None),
            });
        }
        let satellites = vec![
            Satellite { cells: 2, edges: 3 },
            Satellite { cells: 4, edges: 6 },
        ];
        (cells, satellites)
    }

    #[test]
    fn the_same_input_gives_the_same_picture() {
        let (cells, satellites) = sample();
        assert_eq!(
            honeycomb(&cells, &satellites, 40., 24.),
            honeycomb(&cells, &satellites, 40., 24.)
        );
    }

    #[test]
    fn no_two_cells_share_a_place_and_neighbours_touch() {
        let (cells, satellites) = sample();
        let comb = honeycomb(&cells, &satellites, 40., 24.);
        assert_eq!(comb.cells.len(), cells.len());
        let pitch = 40. * 3f32.sqrt();
        for (index, a) in comb.cells.iter().enumerate() {
            let nearest = comb
                .cells
                .iter()
                .enumerate()
                .filter(|(other, _)| *other != index)
                .map(|(_, b)| apart(*a, *b))
                .fold(f32::MAX, f32::min);
            assert!((nearest - pitch).abs() < 0.01, "cell {index}: {nearest}");
        }
    }

    #[test]
    fn a_cell_that_reaches_out_stands_on_the_side_of_its_satellite() {
        let (cells, satellites) = sample();
        let comb = honeycomb(&cells, &satellites, 40., 24.);
        for (index, cell) in cells.iter().enumerate() {
            let Some(satellite) = cell.toward else {
                continue;
            };
            let center = comb.satellites[satellite].center;
            let place = comb.cells[index];
            assert!(
                place.x * center.x + place.y * center.y > 0.,
                "cell {index} faces away from satellite {satellite}"
            );
            // On the rim: no leaf stands farther toward the satellite.
            let toward = |point: Point| point.x * center.x + point.y * center.y;
            for (other, leaf) in cells.iter().enumerate() {
                if leaf.reach != Reach::Out {
                    assert!(toward(comb.cells[other]) <= toward(place) + 0.01);
                }
            }
        }
    }

    #[test]
    fn leaves_fill_the_middle_before_local_callers() {
        let (cells, satellites) = sample();
        let comb = honeycomb(&cells, &satellites, 40., 24.);
        let farthest_leaf = cells
            .iter()
            .zip(&comb.cells)
            .filter(|(cell, _)| cell.reach == Reach::Leaf)
            .map(|(_, place)| place.length())
            .fold(0., f32::max);
        let nearest_local = cells
            .iter()
            .zip(&comb.cells)
            .filter(|(cell, _)| cell.reach == Reach::Local)
            .map(|(_, place)| place.length())
            .fold(f32::MAX, f32::min);
        assert!(farthest_leaf <= nearest_local + 0.01);
        // The first leaf of the input holds the very middle.
        assert_eq!(comb.cells[2], Point::default());
    }

    #[test]
    fn the_busiest_satellite_stands_right_and_none_touch() {
        let satellites: Vec<Satellite> = [2, 9, 4, 1, 4, 30, 3]
            .into_iter()
            .map(|edges| Satellite {
                cells: edges.min(12),
                edges,
            })
            .collect();
        let cells: Vec<Cell> = (0..7).map(|index| cell(Reach::Out, Some(index))).collect();
        let comb = honeycomb(&cells, &satellites, 40., 24.);
        let busiest = &comb.satellites[5];
        assert!(busiest.center.y.abs() < 0.01 && busiest.center.x > 0.);
        // Clockwise by edge count: 30, 9, 4 (the earlier of two), 4, 3, 2, 1.
        let angle = |cluster: &Cluster| {
            let angle = cluster.center.y.atan2(cluster.center.x);
            if angle < -0.001 { angle + TAU } else { angle }
        };
        let by_angle = [5, 1, 2, 4, 6, 0, 3];
        for pair in by_angle.windows(2) {
            assert!(angle(&comb.satellites[pair[0]]) < angle(&comb.satellites[pair[1]]));
        }
        for (index, a) in comb.satellites.iter().enumerate() {
            assert!(
                a.center.length() >= comb.radius + a.radius,
                "over the middle"
            );
            for b in &comb.satellites[index + 1..] {
                assert!(apart(a.center, b.center) >= a.radius + b.radius);
            }
            assert!(a.center.x - a.radius >= comb.min.x && a.center.x + a.radius <= comb.max.x);
        }
    }

    #[test]
    fn an_empty_file_and_a_lone_node_are_laid_out() {
        let empty = honeycomb(&[], &[], 40., 24.);
        assert!(empty.cells.is_empty() && empty.satellites.is_empty());
        let one = honeycomb(
            &[cell(Reach::Out, Some(0))],
            &[Satellite { cells: 0, edges: 1 }],
            40.,
            24.,
        );
        assert_eq!(one.cells, vec![Point::default()]);
        assert_eq!(one.satellites[0].cells.len(), 1);
        assert!(one.satellites[0].center.x > one.radius);
    }

    #[test]
    fn a_few_hundred_cells_keep_their_grid() {
        let cells: Vec<Cell> = (0..400)
            .map(|index| match index % 5 {
                0 => cell(Reach::Out, Some(index % 12)),
                1 => cell(Reach::Local, None),
                _ => cell(Reach::Leaf, None),
            })
            .collect();
        let satellites = vec![Satellite { cells: 8, edges: 9 }; MAX_SATELLITES];
        let comb = honeycomb(&cells, &satellites, 30., 18.);
        let mut places: Vec<(i32, i32)> = comb
            .cells
            .iter()
            .map(|place| (place.x.round() as i32, place.y.round() as i32))
            .collect();
        places.sort_unstable();
        places.dedup();
        assert_eq!(places.len(), 400);
    }

    #[test]
    fn a_hexagon_has_its_first_corner_on_top() {
        let corners = hexagon(Point { x: 10., y: 10. }, 4.);
        assert!((corners[0].x - 10.).abs() < 0.001 && (corners[0].y - 6.).abs() < 0.001);
        assert!((corners[3].y - 14.).abs() < 0.001);
    }
}
