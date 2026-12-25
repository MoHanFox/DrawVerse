//! Compile complete clipping chains, including backdrop-dependent pass-through.
use super::*;

struct Compiler<'a> {
    nodes: &'a [Node],
    children: Vec<Vec<usize>>,
    operations: Vec<Operation>,
    extras: u32,
    surfaces: u32,
    deep: bool,
}
impl Compiler<'_> {
    fn emit(
        &mut self,
        kind: OperationKind,
        node: usize,
        output: u32,
        source: u32,
        backdrop: u32,
        coverage: Option<u32>,
    ) -> Result<(), PlanError> {
        if self.operations.len() > self.nodes.len() * 16 {
            return Err(PlanError::Budget);
        }
        self.surfaces = self.surfaces.max(output + 1);
        self.operations.push(Operation {
            kind,
            node: node as u32,
            output,
            source,
            backdrop,
            coverage,
        });
        Ok(())
    }
    fn group(&mut self, i: usize, depth: u32, before: Option<u32>) -> Result<u32, PlanError> {
        let start = (depth + 1) * 2;
        self.emit(
            if before.is_some() {
                OperationKind::Copy
            } else {
                OperationKind::Clear
            },
            i,
            start,
            before.unwrap_or(0),
            before.unwrap_or(0),
            None,
        )?;
        self.stack(i, depth + 1, start, before)
    }
    fn raw_masked(&mut self, i: usize, depth: u32, output: u32) -> Result<(), PlanError> {
        if self.nodes[i].kind == NodeKind::Group {
            let source = self.group(i, depth, None)?;
            self.emit(OperationKind::MaskSurface, i, output, source, source, None)
        } else {
            self.emit(OperationKind::MaskedRaster, i, output, 0, 0, None)
        }
    }
    fn clip(
        &mut self,
        i: usize,
        depth: u32,
        before: u32,
        output: u32,
        coverage: Option<u32>,
    ) -> Result<(), PlanError> {
        if self.nodes[i].kind == NodeKind::Group {
            let through = self.nodes[i].blend == BlendMode::PassThrough;
            let source = self.group(i, depth, if through { Some(before) } else { None })?;
            self.emit(
                if through {
                    OperationKind::ClipInfluence
                } else {
                    OperationKind::ClipSurface
                },
                i,
                output,
                source,
                before,
                coverage,
            )
        } else {
            self.emit(
                OperationKind::ClipRaster,
                i,
                output,
                before,
                before,
                coverage,
            )
        }
    }
    // Accumulate deep holes separately from color, reusing per-depth scratch.
    fn holes(&mut self, parent: usize, depth: u32) -> Result<Option<u32>, PlanError> {
        if depth > 16 { return Err(PlanError::Budget); }
        let first = self.extras + depth * 3;
        let mut active = None;
        for at in 0..self.children[parent].len() {
            let i = self.children[parent][at];
            let n = &self.nodes[i];
            if !n.visible || n.clipped { continue; }
            let (kind, source) = if n.advanced[0] & 16 != 0 {
                if n.kind == NodeKind::Group {
                    (OperationKind::HoleSurface, self.group(i, depth, None)?)
                } else { (OperationKind::HoleRaster, 0) }
            } else if n.kind == NodeKind::Group {
                let Some(child) = self.holes(i, depth + 1)? else { continue };
                (OperationKind::HoleSurface, child)
            } else { continue };
            if active.is_none() {
                self.emit(OperationKind::Clear, parent, first, 0, 0, None)?;
            }
            let current = active.unwrap_or(first);
            let next = first + u32::from(current == first);
            self.emit(kind, i, next, source, current, None)?;
            active = Some(next);
        }
        Ok(active)
    }
    fn stack(&mut self, parent: usize, depth: u32, mut current: u32, entry: Option<u32>) -> Result<u32, PlanError> {
        if depth > 16 {
            return Err(PlanError::Budget);
        }
        let first = depth * 2;
        let extra = self.extras + depth * 3;
        let mut at = 0;
        while at < self.children[parent].len() {
            let i = self.children[parent][at];
            let mut end = at + 1;
            while end < self.children[parent].len()
                && self.nodes[self.children[parent][end]].clipped
            {
                end += 1;
            }
            if self.nodes[i].clipped || !self.nodes[i].visible || self.nodes[i].empty_raster() {
                at = end;
                continue;
            }
            // Filter bases transform the incoming stack and preserve its alpha.
            // A chain clipped to a filter then uses that same stack for coverage.
            if self.nodes[i].filter.is_some() {
                for n in at..end {
                    let c = self.children[parent][n];
                    if !self.nodes[c].visible || self.nodes[c].empty_raster() { continue; }
                    let next = first + u32::from(current == first);
                    if n == at {
                        self.emit(OperationKind::Raster, c, next, current, current, None)?;
                    } else {
                        self.clip(c, depth, current, next, None)?;
                    }
                    current = next;
                }
                at=end;
                continue;
            }
            if self.nodes[i].kind == NodeKind::Group && self.nodes[i].blend != BlendMode::PassThrough && self.deep {
                if let Some(holes) = self.holes(i, depth + 1)? {
                    let next = first + u32::from(current == first);
                    self.emit(OperationKind::Punch, i, next, holes, current, None)?;
                    current = next;
                }
            }
            let under = if self.nodes[i].advanced[0] & 8 != 0 { entry } else { None };
            let output = first + u32::from(current == first);
            let through = self.nodes[i].blend == BlendMode::PassThrough;
            // Preserve chain boundaries even when a transparent clip is omitted.
            let standalone = self.children[parent][at + 1..end]
                .iter()
                .all(|&child| !self.nodes[child].visible || self.nodes[child].empty_raster());
            if standalone && self.nodes[i].transparent_container(self.nodes) && !self.children[i].iter().any(|&j| self.nodes[j].advanced[0] & 8 != 0) {
                current = self.stack(i, depth, current, entry)?;
                at = end;
                continue;
            }
            // Separate clips use the weighted base alpha over the real backdrop.
            let separate = !standalone && !through && self.nodes[i].advanced[0] & 32 != 0;
            if standalone || separate {
                if self.nodes[i].kind == NodeKind::Group {
                    let source =
                        self.group(i, depth, if through { Some(current) } else { None })?;
                    self.emit(
                        if through {
                            OperationKind::Influence
                        } else {
                            OperationKind::BlendSurface
                        },
                        i,
                        output,
                        source,
                        current,
                        if through { None } else { under },
                    )?;
                } else {
                    self.emit(OperationKind::Raster, i, output, current, current, under)?;
                }
            } else {
                if through {
                    let source = self.group(i, depth, Some(current))?;
                    self.emit(OperationKind::Copy, i, extra + 1, source, source, None)?;
                    let intrinsic = self.group(i, depth, None)?;
                    self.emit(OperationKind::Copy, i, extra, intrinsic, intrinsic, None)?;
                } else {
                    self.raw_masked(i, depth, extra + 1)?;
                }
                let mut source = extra + 1;
                for n in at + 1..end {
                    let c = self.children[parent][n];
                    if !self.nodes[c].visible || self.nodes[c].empty_raster() {
                        continue;
                    }
                    let next = extra + if source == extra + 1 { 2 } else { 1 };
                    self.clip(
                        c,
                        depth,
                        source,
                        next,
                        if through { Some(extra) } else { None },
                    )?;
                    source = next;
                }
                self.emit(
                    if through {
                        OperationKind::Influence
                    } else {
                        OperationKind::ApplyPrepared
                    },
                    i,
                    output,
                    source,
                    current,
                    if through { None } else { under },
                )?;
            }
            current = output;
            if separate {
                self.raw_masked(i, depth, extra)?;
                for n in at + 1..end {
                    let c = self.children[parent][n];
                    if !self.nodes[c].visible || self.nodes[c].empty_raster() { continue; }
                    let next = first + u32::from(current == first);
                    self.clip(c, depth, current, next, Some(extra))?;
                    current = next;
                }
            }
            at = end;
        }
        Ok(current)
    }
}
pub fn compile(nodes: &[Node]) -> Result<(Vec<Operation>, u32, u32), PlanError> {
    let mut children = vec![Vec::new(); nodes.len() + 1];
    let mut max_depth = 0;
    for (i, node) in nodes.iter().enumerate() {
        if node.kind == NodeKind::Mask {
            continue;
        }
        children[node.parent.unwrap_or(nodes.len())].push(i);
        if node.visible {
            let mut parent = node.parent;
            let mut depth = u32::from(node.kind == NodeKind::Group);
            while let Some(p) = parent {
                depth += 1;
                parent = nodes[p].parent;
            }
            max_depth = max_depth.max(depth);
        }
    }
    if max_depth > 16 {
        return Err(PlanError::Budget);
    }
    let mut compiler = Compiler {
        nodes,
        children,
        operations: Vec::new(),
        extras: 2 * (max_depth + 1),
        surfaces: 2,
        deep: nodes.iter().any(|n| n.advanced[0] & 16 != 0),
    };
    compiler.emit(OperationKind::Clear, 0, 0, 1, 1, None)?;
    let output = compiler.stack(nodes.len(), 0, 0, None)?;
    if compiler.surfaces > 85 {
        return Err(PlanError::Budget);
    }
    Ok((compiler.operations, compiler.surfaces, output))
}
