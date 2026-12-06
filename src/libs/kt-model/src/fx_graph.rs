//! Effect graphs (fx-graph-dag, v2a): a chain's wiring, kept as ONE sparse list parallel to the slots.
//!
//! A chain stays `fx: Vec<FxInstance>`; `fx_in[i]` says where slot `i` takes its frame (or its
//! samples) when it is not "the slot before". An empty list is today's line, byte for byte: the
//! field is not written, nothing hashes it, nothing reads it (design D1). Inputs name only EARLIER
//! slots or the chain's Source, so the slot order is always a processing order and a cycle cannot be
//! written. Every rule about a graph lives here, so the model, the reader, the editor and the engine
//! ask one place: `check` (validation), `held_peak` (`MAX_HELD`), `trunk_len`, `reads` (a time kind
//! in an arm is a second read of the layer, the owner's Q3 b, design D2), `remove_slot` and
//! `insert_slot` (one rule for every removal and insertion), `canonical` (a line is the empty list).

use serde::{Deserialize, Serialize};

use crate::{BlendMode, FxInstance};

/// The most frames a lowered program holds at once (design D3): bounds the memory of a layer.
pub const MAX_HELD: usize = 4;
/// The most reads of its source one layer makes (design D2): each read is a decode and a cache
/// footprint, the cost the owner accepted for a time kind in a branch.
pub const MAX_READS: usize = 4;
/// The most inputs a node takes past its main and second ones (fx-graph-outputs D9): a Sum of five
/// (four bands and a dry), a channel join of four.
pub const MAX_MORE: usize = 3;

/// Where a slot takes an input from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FxIn {
    /// The slot before (the Source for slot 0): the line.
    #[default]
    Prev,
    /// The chain's input: the decoded frame after the leading Geometry node, a patch's target.
    Source,
    /// An earlier slot's output.
    Slot(u32),
    /// An earlier slot's EXTRA output `k` ≥ 1 (fx-graph-outputs D1): `Decl.outputs[k − 1]` — a band, a matte, a wet.
    /// Output 0 is written `Slot(n)`, so every file without extra outputs keeps its text.
    Out(u32, u8),
}

/// How a matte input becomes a coverage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatteFrom {
    Alpha,
    Luma,
    InvAlpha,
    InvLuma,
}

/// A Merge's Matte input.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Matte {
    pub from: FxIn,
    pub by: MatteFrom,
}

/// A node's inputs past its second one (fx-graph-outputs D9), packed from the first: a Sum's further
/// layers. Written as a list, absent when empty, so every file without them keeps its text.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct More([Option<FxIn>; MAX_MORE]);

impl More {
    pub const NONE: More = More([None; MAX_MORE]);

    /// The first `MAX_MORE` of `ins`.
    pub fn of(ins: &[FxIn]) -> More {
        let mut m = More::NONE;
        for (d, x) in m.0.iter_mut().zip(ins) {
            *d = Some(*x);
        }
        m
    }

    pub fn is_empty(&self) -> bool {
        self.0[0].is_none()
    }

    pub fn len(&self) -> usize {
        self.0.iter().take_while(|x| x.is_some()).count()
    }

    pub fn get(&self, k: usize) -> Option<FxIn> {
        self.0.get(k).copied().flatten()
    }

    pub fn iter(&self) -> impl Iterator<Item = FxIn> + '_ {
        self.0.iter().map_while(|x| *x)
    }

    /// Every input mapped.
    pub fn map(self, f: impl Fn(FxIn) -> FxIn) -> More {
        More(self.0.map(|x| x.map(&f)))
    }

    /// Input `k` set (`None` removes it and packs the rest); past the packed end it is appended.
    pub fn set(&mut self, k: usize, x: Option<FxIn>) {
        let mut v: Vec<FxIn> = self.iter().collect();
        match x {
            Some(x) if k < v.len() => v[k] = x,
            Some(x) => v.push(x),
            None if k < v.len() => {
                v.remove(k);
            }
            None => {}
        }
        *self = More::of(&v);
    }
}

impl Serialize for More {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_seq(self.iter())
    }
}

impl<'de> Deserialize<'de> for More {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<More, D::Error> {
        let v = Vec::<FxIn>::deserialize(d)?;
        if v.len() > MAX_MORE {
            return Err(serde::de::Error::custom(format!("more than {MAX_MORE} further inputs")));
        }
        Ok(More::of(&v))
    }
}

/// One slot's inputs: `main` (a Merge's Background), `second` (a Merge's Foreground), `matte`, `more`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub struct SlotInputs {
    #[serde(default, skip_serializing_if = "is_prev")]
    pub main: FxIn,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub second: Option<FxIn>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub matte: Option<Matte>,
    /// The slot's SOURCE input (second-source-input): another event, a track, an instance or a place the
    /// kind reads (`kt_plugin_api::Decl::sources`, its first).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<crate::sources::SourceRef>,
    /// Further inputs (fx-graph-outputs D9): a Sum's further layers.
    #[serde(default, skip_serializing_if = "More::is_empty")]
    pub more: More,
}

fn is_prev(i: &FxIn) -> bool {
    *i == FxIn::Prev
}

impl SlotInputs {
    /// The line's entry: the slot before, nothing else.
    pub fn is_line(&self) -> bool {
        *self == SlotInputs::default()
    }

    /// Every wire mapped (main, second, matte, more); the source stays.
    pub fn map(self, f: impl Fn(FxIn) -> FxIn) -> SlotInputs {
        SlotInputs {
            main: f(self.main),
            second: self.second.map(&f),
            matte: self.matte.map(|m| Matte { from: f(m.from), by: m.by }),
            source: self.source,
            more: self.more.map(&f),
        }
    }
}

/// A Merge's mode: the picture's nine layer blend modes (their kernels, design D3), the sound's sum
/// and crossfade (design D4).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeMode {
    Blend(BlendMode),
    Sum,
    Crossfade,
}

impl MergeMode {
    /// A mode of the sound lane.
    pub fn is_sound(self) -> bool {
        matches!(self, MergeMode::Sum | MergeMode::Crossfade)
    }
}

impl Default for MergeMode {
    fn default() -> Self {
        MergeMode::Blend(BlendMode::Normal)
    }
}

/// A node of the graph with its address resolved: the Source or a slot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Node {
    Source,
    /// A slot's output: 0 its line output, k ≥ 1 its declared output `k − 1` (fx-graph-outputs).
    Slot(usize, u8),
}

impl Node {
    /// Position in processing order: the Source before slot 0.
    fn pos(self) -> isize {
        match self {
            Node::Source => -1,
            Node::Slot(j, _) => j as isize,
        }
    }
}

/// Slot `i`'s inputs (the tail of a short list is the line).
pub fn inputs(fx_in: &[SlotInputs], i: usize) -> SlotInputs {
    fx_in.get(i).copied().unwrap_or_default()
}

/// `input` of slot `i`, resolved.
pub fn resolve(i: usize, input: FxIn) -> Node {
    match input {
        FxIn::Prev if i == 0 => Node::Source,
        FxIn::Prev => Node::Slot(i - 1, 0),
        FxIn::Source => Node::Source,
        FxIn::Slot(j) => Node::Slot(j as usize, 0),
        FxIn::Out(j, k) => Node::Slot(j as usize, k),
    }
}

/// `node` as slot `i` writes it: the slot before is `Prev`.
pub fn encode(i: usize, node: Node) -> FxIn {
    match node {
        Node::Source if i == 0 => FxIn::Prev,
        Node::Source => FxIn::Source,
        Node::Slot(j, 0) if j + 1 == i => FxIn::Prev,
        Node::Slot(j, 0) => FxIn::Slot(j as u32),
        Node::Slot(j, k) => FxIn::Out(j as u32, k),
    }
}

/// Every input of slot `i`, resolved: (node, which socket).
pub fn reads_of(fx_in: &[SlotInputs], i: usize) -> impl Iterator<Item = (Node, Socket)> {
    let s = inputs(fx_in, i);
    std::iter::once((resolve(i, s.main), Socket::Main))
        .chain(s.second.map(|x| (resolve(i, x), Socket::Second)))
        .chain(s.matte.map(|m| (resolve(i, m.from), Socket::Matte)))
        .chain((0..s.more.len()).map(move |k| (resolve(i, s.more.get(k).unwrap_or_default()), Socket::More(k as u8))))
}

/// A slot's input socket.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Socket {
    Main,
    Second,
    Matte,
    /// Further input `k` (fx-graph-outputs D9).
    More(u8),
}

/// The canonical list: every entry re-encoded (`Slot(i-1)` is `Prev`), the line's tail dropped, so
/// a line is the EMPTY list and is written, hashed and compared as before graphs existed.
pub fn canonical(fx_in: &mut Vec<SlotInputs>, n: usize) {
    fx_in.truncate(n);
    for (i, s) in fx_in.iter_mut().enumerate() {
        *s = s.map(|x| encode(i, resolve(i, x)));
    }
    while fx_in.last().is_some_and(SlotInputs::is_line) {
        fx_in.pop();
    }
}

/// Whether the wiring is a line.
pub fn is_line(fx_in: &[SlotInputs]) -> bool {
    fx_in.iter().all(SlotInputs::is_line)
}

/// Why a graph is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GraphWhy {
    /// An input names this slot or a later one (it would close a loop or point forward).
    Forward,
    /// A Foreground or a Matte on a kind that has no such socket.
    SocketOnPlain,
    /// The leading Geometry node stands after a branch (it places the frame and sets the decode
    /// step for the whole layer, design D2).
    LeadInArm,
    /// More than `MAX_HELD` frames held at once.
    TooManyHeld,
    /// More than `MAX_READS` reads of the source.
    TooManyReads,
    /// A Matte on a SOUND chain: the sound has no coverage to make (a sound Merge sums or crossfades,
    /// design D4).
    MatteOnSound,
    /// A time kind in an arm whose own path from the Source branches: a read is a LINE (design D2),
    /// so it reads exactly as an event with that line does.
    ReadBranches,
    /// A Merge whose mode belongs to the other lane: a picture's blend mode on a sound chain summed
    /// silently, a sum on a picture chain has no kernel (design D4).
    ModeOnLane,
    /// The wiring list is longer than the chain.
    TooLong,
    /// A wire from an output the slot's kind does not declare (fx-graph-outputs D1).
    NoSuchOutput,
}

/// A refusal with the slot's address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraphError {
    pub slot: usize,
    pub why: GraphWhy,
}

/// `check` for a chain on its lane: a sound chain runs its graph since v2c (design D4); it takes no
/// Matte, and a Merge's mode is its lane's.
pub fn check_lane(fx: &[FxInstance], fx_in: &[SlotInputs], lead: usize, sound: bool) -> Result<(), GraphError> {
    if sound && let Some(slot) = fx_in.iter().position(|s| s.matte.is_some()) {
        return Err(GraphError { slot, why: GraphWhy::MatteOnSound });
    }
    if let Some(slot) = fx.iter().position(|f| matches!(f, FxInstance::Merge { mode, .. } if mode.is_sound() != sound)) {
        return Err(GraphError { slot, why: GraphWhy::ModeOnLane });
    }
    check(fx, fx_in, lead)
}

/// Validate a chain's wiring (`Project::validate`, the reader, the editor before a command).
/// `lead` is the leading Geometry node's position (`geometry_pos`; it stands before that slot).
pub fn check(fx: &[FxInstance], fx_in: &[SlotInputs], lead: usize) -> Result<(), GraphError> {
    if fx_in.is_empty() {
        return Ok(());
    }
    if fx_in.len() > fx.len() {
        return Err(GraphError { slot: fx_in.len() - 1, why: GraphWhy::TooLong });
    }
    for (i, f) in fx.iter().enumerate() {
        let s = inputs(fx_in, i);
        for (node, _) in reads_of(fx_in, i) {
            if node.pos() >= i as isize {
                return Err(GraphError { slot: i, why: GraphWhy::Forward });
            }
            if let Node::Slot(j, k) = node
                && k > 0
                && fx.get(j).is_none_or(|f| f.outputs().len() < k as usize)
            {
                return Err(GraphError { slot: i, why: GraphWhy::NoSuchOutput });
            }
        }
        // a second input on a Merge (its Foreground) or on a keyed effect (its key, design D4)
        // further inputs on a node that takes them (a Sum, design D9)
        if (s.second.is_some() && !f.is_merge() && !f.has_key_socket())
            || (s.matte.is_some() && !f.is_merge())
            || s.more.len() > f.more_inputs()
        {
            return Err(GraphError { slot: i, why: GraphWhy::SocketOnPlain });
        }
    }
    if lead > 0 && trunk_len(fx_in, fx.len()) < lead {
        return Err(GraphError { slot: lead.min(fx.len().saturating_sub(1)), why: GraphWhy::LeadInArm });
    }
    if held_peak(fx_in, fx.len()) > MAX_HELD {
        return Err(GraphError { slot: fx.len().saturating_sub(1), why: GraphWhy::TooManyHeld });
    }
    let reads = reads(fx, fx_in);
    if let Some(r) = reads.iter().find(|r| !r.fx_in.is_empty()) {
        return Err(GraphError { slot: r.slot, why: GraphWhy::ReadBranches });
    }
    if 1 + reads.len() > MAX_READS {
        return Err(GraphError { slot: fx.len().saturating_sub(1), why: GraphWhy::TooManyReads });
    }
    Ok(())
}

/// The trunk: how many leading slots run before the first branch point. A value read by anything
/// but the next slot's main input is a branch point; the trunk ends with it (the Source read twice:
/// an empty trunk). A line is all trunk.
pub fn trunk_len(fx_in: &[SlotInputs], n: usize) -> usize {
    let mut t = n;
    for i in 0..n {
        for (node, socket) in reads_of(fx_in, i) {
            let trivial = socket == Socket::Main && node.pos() + 1 == i as isize;
            if !trivial {
                t = t.min((node.pos() + 1) as usize);
            }
        }
    }
    t
}

/// The slots that reach the last slot (the Output) through some path; the others dangle (kept,
/// drawn dim, not run).
pub fn reaches_output(fx_in: &[SlotInputs], n: usize) -> Vec<bool> {
    let mut live = vec![false; n];
    if n == 0 {
        return live;
    }
    live[n - 1] = true;
    for i in (0..n).rev() {
        if !live[i] {
            continue;
        }
        for (node, _) in reads_of(fx_in, i) {
            if let Node::Slot(j, _) = node {
                live[j] = true;
            }
        }
    }
    live
}

/// The most values held at once by the lowered program (design D3): a value read by anything but
/// the next slot's main input is held from where it is made until its last reader.
pub fn held_peak(fx_in: &[SlotInputs], n: usize) -> usize {
    if is_line(fx_in) {
        return 0;
    }
    // value index: -1 the Source, j a slot; (made at, last read, held)
    let mut last = std::collections::BTreeMap::<isize, (isize, bool)>::new();
    for i in 0..n {
        for (node, socket) in reads_of(fx_in, i) {
            let v = node.pos();
            let trivial = socket == Socket::Main && v + 1 == i as isize;
            let e = last.entry(v).or_insert((i as isize, false));
            e.0 = e.0.max(i as isize);
            e.1 |= !trivial;
        }
    }
    let mut peak = 0;
    for p in -1..n as isize {
        let held = last.iter().filter(|(v, (end, held))| *held && **v <= p && p < *end).count();
        peak = peak.max(held);
    }
    peak
}

/// Slot `t` stands on EVERY path to the Output: no live slot after it reads a value from before it
/// (a trunk slot, and a slot past the join of the arms). A warp there is the speed of the whole layer,
/// whatever branches before it; one that some path goes round is its arm's own read (design D2).
pub fn is_whole(fx_in: &[SlotInputs], n: usize, t: usize) -> bool {
    if is_line(fx_in) {
        return t < n;
    }
    let live = reaches_output(fx_in, n);
    t < n && live[t] && (t + 1..n).filter(|i| live[*i]).all(|i| reads_of(fx_in, i).all(|(node, _)| node.pos() >= t as isize))
}

/// The slot that sets the speed at which a layer of this chain consumes its source: the first warp on
/// every path (`is_whole`). A warp in an arm sets the speed of its own read.
pub fn own_warp(fx: &[FxInstance], fx_in: &[SlotInputs]) -> Option<usize> {
    let mut warps = (0..fx.len()).filter(|i| fx[*i].warps_time());
    if is_line(fx_in) { warps.next() } else { warps.find(|i| is_whole(fx_in, fx.len(), *i)) }
}

/// The ancestors of slot `t` (the slots its inputs reach back to), with `t`, ascending.
pub fn ancestors(fx_in: &[SlotInputs], t: usize) -> Vec<usize> {
    let mut keep = vec![false; t + 1];
    keep[t] = true;
    for i in (0..=t).rev() {
        if !keep[i] {
            continue;
        }
        for (node, _) in reads_of(fx_in, i) {
            if let Node::Slot(j, _) = node {
                keep[j] = true;
            }
        }
    }
    (0..=t).filter(|i| keep[*i]).collect()
}

/// The derived chain made of `keep` (ascending original slots): its wiring re-addressed, an input
/// from outside it becomes the Source. The slots themselves are the caller's to pick.
pub fn derive(fx_in: &[SlotInputs], keep: &[usize]) -> Vec<SlotInputs> {
    let at = |node: Node, i: usize| -> FxIn {
        let n = match node {
            Node::Source => Node::Source,
            Node::Slot(j, out) => keep.iter().position(|k| *k == j).map_or(Node::Source, |p| Node::Slot(p, out)),
        };
        encode(i, n)
    };
    let mut out: Vec<SlotInputs> = keep
        .iter()
        .enumerate()
        .map(|(i, &k)| {
            inputs(fx_in, k).map(|x| at(resolve(k, x), i))
        })
        .collect();
    canonical(&mut out, keep.len());
    out
}

/// A read of the layer's source opened by a time kind in an arm (design D2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Read {
    /// The time kind's slot: the read's Output.
    pub slot: usize,
    /// The derived chain's slots (the time kind's ancestors and itself), ascending.
    pub keep: Vec<usize>,
    /// The derived chain's wiring.
    pub fx_in: Vec<SlotInputs>,
    /// The reads the derived chain opens itself (a time kind in ITS arms).
    pub nested: Vec<Read>,
}

/// The reads a chain opens beyond its own (read 0): one per time kind that stands in an arm and
/// reaches the Output. A command refuses one that stands past the join of the arms (its read would
/// branch, `ReadBranches`); a chain a layer extended can hold it, and its readers ask `line_reads`. A graph with none reads one source, as its line does.
pub fn reads(fx: &[FxInstance], fx_in: &[SlotInputs]) -> Vec<Read> {
    reads_owned(fx, fx_in, &(0..fx.len()).collect::<Vec<_>>(), None)
}

/// The reads the RENDER opens: the lines among them. A layer's effects follow its target's Output with
/// no check, so a time kind can stand past the join of the target's arms: a warp there is the speed of
/// the whole layer (`own_warp`), a stream's front would branch and the slot passes the frame.
pub fn line_reads(fx: &[FxInstance], fx_in: &[SlotInputs]) -> Vec<Read> {
    let mut r = reads(fx, fx_in);
    r.retain(|r| r.fx_in.is_empty());
    r
}

/// `idx` maps the derived chain's slots to `fx`; `own` is the derived chain's own time kind (its
/// Output), which decides how the read reads and opens nothing again.
fn reads_owned(fx: &[FxInstance], fx_in: &[SlotInputs], idx: &[usize], own: Option<usize>) -> Vec<Read> {
    if is_line(fx_in) {
        return Vec::new();
    }
    let n = idx.len();
    let trunk = trunk_len(fx_in, n);
    let live = reaches_output(fx_in, n);
    let mut out = Vec::new();
    for t in trunk..n {
        if Some(t) == own || !live[t] || !fx[idx[t]].is_time_kind() {
            continue;
        }
        let keep = ancestors(fx_in, t);
        let sub = derive(fx_in, &keep);
        let sub_idx: Vec<usize> = keep.iter().map(|k| idx[*k]).collect();
        let nested = reads_owned(fx, &sub, &sub_idx, Some(keep.len() - 1));
        out.push(Read { slot: idx[t], keep: sub_idx, fx_in: sub, nested });
    }
    out
}

/// How many reads the layer makes: its own and every nested one.
pub fn read_count(fx: &[FxInstance], fx_in: &[SlotInputs]) -> usize {
    fn count(r: &[Read]) -> usize {
        r.iter().map(|r| 1 + count(&r.nested)).sum()
    }
    1 + count(&reads(fx, fx_in))
}

/// Remove slot `i` from the wiring (ONE rule for every removal, design D6: the cross, Delete, the
/// pair mirror, a bake): a slot that read `i` reads `i`'s own main input instead, and every later
/// address moves down by one. The caller removes the slot from `fx` and its parallel lists.
pub fn remove_slot(fx_in: &mut Vec<SlotInputs>, n: usize, i: usize) {
    if fx_in.is_empty() || i >= n {
        return;
    }
    let gone = resolve(i, inputs(fx_in, i).main);
    let fix = |node: Node| -> Node {
        match node {
            // a reader of the removed slot, of any of its outputs, reads its main input instead
            Node::Slot(j, _) if j == i => gone,
            Node::Slot(j, out) if j > i => Node::Slot(j - 1, out),
            other => other,
        }
    };
    let mut out = Vec::with_capacity(n - 1);
    for k in (0..n).filter(|k| *k != i) {
        let at = out.len();
        out.push(inputs(fx_in, k).map(|x| encode(at, fix(resolve(k, x)))));
    }
    canonical(&mut out, n - 1);
    *fx_in = out;
}

/// Insert a slot at `i` ON THE WIRE into slot `i` (design D8, "insert on a wire"): the new slot takes
/// the old slot `i`'s main input, the old slot reads the new one, every later address moves up. A
/// line stays a line. The caller inserts into `fx` and its parallel lists.
pub fn insert_slot(fx_in: &mut Vec<SlotInputs>, n: usize, i: usize) {
    if fx_in.is_empty() {
        return;
    }
    let i = i.min(n);
    let up = |node: Node| -> Node {
        match node {
            Node::Slot(j, out) if j >= i => Node::Slot(j + 1, out),
            other => other,
        }
    };
    let mut out = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let at = k;
        if k == i {
            let main = if i < n { resolve(i, inputs(fx_in, i).main) } else { resolve(i, FxIn::Prev) };
            out.push(SlotInputs { main: encode(at, up(main)), ..Default::default() });
            continue;
        }
        let o = if k < i { k } else { k - 1 };
        let s = inputs(fx_in, o);
        let main = if o == i { Node::Slot(i, 0) } else { up(resolve(o, s.main)) };
        out.push(SlotInputs { main: encode(at, main), ..s.map(|x| encode(at, up(resolve(o, x)))) });
    }
    canonical(&mut out, n + 1);
    *fx_in = out;
}

/// A stable topological order of `n` slots whose inputs are `edges(i)` (any slots, possibly later):
/// the editor's wire that points forward re-sorts the slots with it (design D1). `None` — a loop.
/// Stable: among the slots ready at a step, the lowest current index goes first, so a valid order
/// is returned unchanged.
pub fn topo_order(n: usize, edges: impl Fn(usize) -> Vec<usize>) -> Option<Vec<usize>> {
    let mut indeg = vec![0usize; n];
    let mut readers = vec![Vec::new(); n];
    for (i, deg) in indeg.iter_mut().enumerate() {
        for j in edges(i) {
            if j >= n {
                return None;
            }
            *deg += 1;
            readers[j].push(i);
        }
    }
    let mut ready: std::collections::BTreeSet<usize> = (0..n).filter(|i| indeg[*i] == 0).collect();
    let mut out = Vec::with_capacity(n);
    while let Some(&i) = ready.iter().next() {
        ready.remove(&i);
        out.push(i);
        for &r in &readers[i] {
            indeg[r] -= 1;
            if indeg[r] == 0 {
                ready.insert(r);
            }
        }
    }
    (out.len() == n).then_some(out)
}

/// The wiring of the chain without the slots `drop` names (bypassed, inert), each removed by the one
/// rule (`remove_slot`): a reader of a dropped slot reads its input, as a bypassed slot passes it.
pub fn without(fx_in: &[SlotInputs], n: usize, drop: impl Fn(usize) -> bool) -> Vec<SlotInputs> {
    let mut out = fx_in.to_vec();
    if out.is_empty() {
        return out;
    }
    let mut len = n;
    for i in (0..n).rev() {
        if drop(i) {
            remove_slot(&mut out, len, i);
            len -= 1;
        }
    }
    out
}

/// Splice a patch's wiring after a target of `n0` slots (design D6): the patch's Source is the
/// target's Output, its slot addresses move by `n0`; `m` is the patch's length. A line spliced after
/// a line stays the empty list.
pub fn splice(target: &mut Vec<SlotInputs>, n0: usize, patch: &[SlotInputs], m: usize) {
    if patch.is_empty() {
        return;
    }
    let out_of = |node: Node| -> Node {
        match node {
            Node::Source if n0 == 0 => Node::Source,
            Node::Source => Node::Slot(n0 - 1, 0),
            Node::Slot(j, out) => Node::Slot(n0 + j, out),
        }
    };
    target.resize(n0, SlotInputs::default());
    for j in 0..m {
        let at = n0 + j;
        target.push(inputs(patch, j).map(|x| encode(at, out_of(resolve(j, x)))));
    }
    canonical(target, n0 + m);
}

/// The engine's leading Geometry node materialized at `pos` of an active chain of `n` slots: it
/// stands on the OUTPUT of what it reads, so every reader of that value reads the frame after it —
/// design D1's Source is "the decoded frame after the leading Geometry node", and the lead stands
/// before the first branch even when the branch is the value right before it.
pub fn insert_lead(fx_in: &mut Vec<SlotInputs>, n: usize, pos: usize) {
    if fx_in.is_empty() {
        return;
    }
    insert_slot(fx_in, n, pos);
    let pos = pos.min(n);
    let before = resolve(pos, inputs(fx_in, pos).main);
    fx_in.resize(n + 1, SlotInputs::default());
    let lead = |i: usize, x: FxIn| if resolve(i, x) == before { encode(i, Node::Slot(pos, 0)) } else { x };
    for (i, s) in fx_in.iter_mut().enumerate().skip(pos + 1) {
        *s = s.map(|x| lead(i, x));
    }
    canonical(fx_in, n + 1);
}
