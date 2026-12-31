//! The same compositor accepts dense rows and ordered display sample coordinates.
use super::*;

impl DocumentSnapshot {
    /// Hint the vertical sample pattern before consuming a downscaled viewport.
    /// This only records tile-local rows. The first actual read schedules copies.
    pub fn plan_sampled_rows(&self, xs:&[u32], ys:&[u32]) {
        let (Some(&left),Some(&right))=(xs.first(),xs.last()) else {return};
        if right>=self.width || left>right {return;}
        let Some(first)=ys.iter().copied().find(|&y|y<self.height) else {return};
        let Some(last)=ys.iter().rev().copied().find(|&y|y<self.height) else {return};
        let count=ys.iter().filter(|&&y|y<self.height).count();
        if last<first || count.saturating_mul(4) > (last-first) as usize + 64 {return;}
        for layer in &self.layers {
            if layer.tiles.is_empty() || !layer.properties.visible {continue;}
            let mut rows=std::collections::HashMap::<i32,u64>::new();
            for &y in ys.iter().filter(|&&y|y<self.height) {
                let local=i64::from(y)-i64::from(layer.appearance.offset_y);
                *rows.entry(local.div_euclid(64) as i32).or_default() |= 1u64 << local.rem_euclid(64);
            }
            let x0=(i64::from(left)-i64::from(layer.appearance.offset_x)).div_euclid(64) as i32;
            let x1=(i64::from(right)-i64::from(layer.appearance.offset_x)).div_euclid(64) as i32;
            for (coord,tile) in &layer.tiles {
                if !(x0..=x1).contains(&coord.signed_x()) {continue;}
                if let Some(&mask)=rows.get(&coord.signed_y()) {
                    if mask.count_ones()<=16 {tile.plan_rgba_rows(mask);}
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) enum RowSamples<'a> {
    Dense { x: u32, count: u32 },
    Sparse(&'a [u32]),
}

impl RowSamples<'_> {
    pub fn len(self) -> usize {
        match self {
            Self::Dense { count, .. } => count as usize,
            Self::Sparse(xs) => xs.len(),
        }
    }

    pub fn x(self, index: usize) -> u32 {
        match self {
            Self::Dense { x, .. } => x + index as u32,
            Self::Sparse(xs) => xs[index],
        }
    }

    pub fn read(self, layer: &Layer, y: u32) -> Result<Vec<Pixel>> {
        let xs = match self {
            Self::Dense { x, count } => return layer.read_canvas_row(x, y, count),
            Self::Sparse(xs) => xs,
        };
        let y = i64::from(y) - i64::from(layer.appearance.offset_y);
        let mut output = vec![Pixel::TRANSPARENT; xs.len()];
        let mut first = 0;
        let mut row = [[0.;4];64];
        let local_y = y.rem_euclid(64) as usize;
        while first < xs.len() {
            let x = i64::from(xs[first]) - i64::from(layer.appearance.offset_x);
            let tile_x = x.div_euclid(64);
            let mut end = first + 1;
            while end < xs.len()
                && (i64::from(xs[end]) - i64::from(layer.appearance.offset_x)).div_euclid(64)
                    == tile_x
            {
                end += 1;
            }
            // One fallible page pin per sampled tile run; no reads of intervening
            // tiles or compositing of pixels that the display will discard.
            if let Some(tile) = layer.tiles.get(&TileCoord::from_signed(
                tile_x as i32,
                y.div_euclid(64) as i32,
            )) {
                let local_x = |i:usize| (i64::from(xs[i]) - i64::from(layer.appearance.offset_x))
                    .rem_euclid(64) as usize;
                if tile.device_row(local_y, &mut row)? {
                    for i in first..end {
                        output[i] = Pixel::from_device(row[local_x(i)]);
                    }
                } else {
                    let pixels = tile.try_pixels()?;
                    for i in first..end {
                        output[i] = pixels[local_y * 64 + local_x(i)];
                    }
                }
            } else {
                for i in first..end {
                    output[i] = layer
                        .default_pixel(i64::from(xs[i]) - i64::from(layer.appearance.offset_x), y);
                }
            }
            first = end;
        }
        Ok(output)
    }
}
