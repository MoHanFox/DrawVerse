//! Load source coverage, independently of the thumbnail/display and layer selection.
use super::*;
use crate::{SelectionKind, SelectionMask, SelectionShape};

impl Document {
    pub fn layer_alpha_shape(&self, id: LayerId) -> Result<SelectionShape> {
        let mut pages=self.layer_alpha_pages(id,false)?;
        pages.pop().ok_or(Error::InvalidArgument("empty alpha pages"))
    }

    pub fn selection_from_layer_alpha(&self,id:LayerId,op:crate::SelectionOperation)->Result<crate::Selection> {
        use crate::SelectionOperation as Op;
        let mut pages=self.layer_alpha_pages(id,true)?;
        let mut result=self.selection.clone();
        let intersect=pages.len()>1 && op==Op::Intersect && result.enabled();
        let mut operation=if intersect {Op::Replace} else {op};
        for mut page in pages.drain(..) {
            // Intersect each disjoint band against the original selection, then
            // union the bands. Sequential intersections would yield an empty mask.
            if intersect {
                let mask=page.mask.take().ok_or(Error::InvalidArgument("alpha page"))?;
                let mut alpha=mask.alpha_bytes();
                let mut row=vec![0.;mask.width() as usize];
                for (j,values) in alpha.chunks_mut(row.len()).enumerate() {
                    self.selection.coverage_span(page.x+0.5,page.y+j as f64+0.5,&mut row);
                    for (v,&a) in values.iter_mut().zip(&row) {
                        *v=(*v).min((a*255.).round() as u8);
                    }
                }
                page.mask=Some(SelectionMask::from_alpha(mask.width(),mask.height(),alpha)?);
            }
            result=result.apply(page,operation,self.width,self.height)?;
            if operation!=Op::Subtract {operation=Op::Add;}
        }
        Ok(result)
    }

    fn layer_alpha_pages(&self,id:LayerId,paged:bool)->Result<Vec<SelectionShape>> {
        self.idle()?;
        let layer = &self.layers[self.layer_index(id)?];
        // Implicit backgrounds/masks may be enormous: retain their exact rectangle
        // without scanning or allocating a canvas-sized coverage buffer.
        if !layer.group && layer.tiles.is_empty() {
            let (x, y, w, h) = if layer.mask {
                (0, 0, i64::from(self.width), i64::from(self.height))
            } else {
                let x = i64::from(layer.appearance.offset_x).max(0);
                let y = i64::from(layer.appearance.offset_y).max(0);
                let right = (i64::from(layer.appearance.offset_x) + i64::from(layer.white.0))
                    .min(i64::from(self.width));
                let bottom = (i64::from(layer.appearance.offset_y) + i64::from(layer.white.1))
                    .min(i64::from(self.height));
                (x, y, right - x, bottom - y)
            };
            if w > 0 && h > 0 {
                return Ok(vec![SelectionShape::geometry(
                    SelectionKind::Rectangle,
                    x as f64,
                    y as f64,
                    w as f64,
                    h as f64,
                    false,
                )]);
            }
        }
        let mut layers = if layer.group {
            self.layers[self.subtree(id)?].to_vec()
        } else {
            vec![layer.clone()]
        };
        let root = layers.last_mut().expect("layer subtree root");
        root.parent = 0;
        root.properties = LayerProperties::default();
        root.appearance.fill = 1.;
        root.appearance.blend = crate::BlendMode::Normal;
        root.clipped = false;
        let mut bounds = [i64::from(self.width), i64::from(self.height), 0, 0];
        for source in layers.iter().filter(|l| !l.group && !l.mask) {
            let ox = i64::from(source.appearance.offset_x);
            let oy = i64::from(source.appearance.offset_y);
            let mut include = |x: i64, y: i64, w: i64, h: i64| {
                bounds[0] = bounds[0].min(x.max(0));
                bounds[1] = bounds[1].min(y.max(0));
                bounds[2] = bounds[2].max((x + w).min(i64::from(self.width)));
                bounds[3] = bounds[3].max((y + h).min(i64::from(self.height)));
            };
            if source.white.0 > 0 && source.white.1 > 0 {
                include(ox, oy, source.white.0.into(), source.white.1.into());
            }
            for key in source.tiles.keys() {
                include(
                    ox + i64::from(key.signed_x()) * 64,
                    oy + i64::from(key.signed_y()) * 64,
                    64,
                    64,
                );
            }
        }
        if layer.mask {
            bounds = [0, 0, self.width.into(), self.height.into()];
        }
        let read = |x, y, count| -> Result<Vec<u8>> {
            let row = if layer.group {
                groups::composite_row(&layers, x, y, count)?
            } else {
                layer.read_canvas_row(x, y, count)?
            };
            Ok(row
                .into_iter()
                .map(|p| {
                    let alpha = if layer.mask {
                        1. - p.alpha()
                    } else {
                        p.alpha()
                    };
                    (alpha * 255.).round().clamp(0., 255.) as u8
                })
                .collect())
        };
        let mut tight = [self.width, self.height, 0, 0];
        let mut nonzero = 0u64;
        let mut opaque = true;
        if bounds[2] > bounds[0] && bounds[3] > bounds[1] {
            let left = bounds[0] as u32;
            let width = (bounds[2] - bounds[0]) as u32;
            for y in bounds[1] as u32..bounds[3] as u32 {
                for (i, alpha) in read(left, y, width)?.into_iter().enumerate() {
                    if alpha != 0 {
                        let x = left + i as u32;
                        tight = [
                            tight[0].min(x),
                            tight[1].min(y),
                            tight[2].max(x + 1),
                            tight[3].max(y + 1),
                        ];
                        nonzero += 1;
                        opaque &= alpha == 255;
                    }
                }
                self.pool.trim()?;
            }
        }
        let (left, top, width, height) = if nonzero == 0 {
            (0, 0, 1, 1)
        } else {
            (tight[0], tight[1], tight[2] - tight[0], tight[3] - tight[1])
        };
        let bytes = u64::from(width) * u64::from(height);
        let rectangle = opaque && nonzero == bytes;
        let mut shape = SelectionShape::geometry(
            if rectangle {
                SelectionKind::Rectangle
            } else {
                SelectionKind::Mask
            },
            left.into(),
            top.into(),
            width.into(),
            height.into(),
            false,
        );
        if rectangle {return Ok(vec![shape]);}
        let rows=(crate::MAX_SELECTION_MASK_BYTES / width as usize) as u32;
        if rows==0 || (!paged && height>rows) || height.div_ceil(rows) as usize>crate::MAX_SELECTION_STEPS {
            return Err(Error::ResourceLimit("layer alpha selection pages"));
        }
        let mut pages=Vec::new();
        for y0 in (top..top+height).step_by(rows as usize) {
            let h=rows.min(top+height-y0);
            let mut alpha=Vec::new();
            alpha.try_reserve_exact(width as usize*h as usize)
                .map_err(|_|Error::ResourceLimit("layer alpha selection allocation"))?;
            if nonzero==0 {alpha.push(0);}
            else {
                for y in y0..y0+h {
                    alpha.extend(read(left,y,width)?);
                    self.pool.trim()?;
                }
            }
            if nonzero>0 && alpha.iter().all(|&a|a==0) {continue;}
            shape.y=y0.into();
            shape.height=h.into();
            shape.mask=Some(SelectionMask::from_alpha(width,h,alpha)?);
            pages.push(shape.clone());
        }
        Ok(pages)
    }
}

#[cfg(test)]
#[path = "tests/selection_alpha_tests.rs"]
mod tests;
