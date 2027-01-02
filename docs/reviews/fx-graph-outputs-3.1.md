# Review: fx-graph-outputs 3.1 (fx-graph, `eeb194d3` on `fx-graph-outputs-2`)

spec-features, 2026-12-08, against orch `5b7596cf`. I read the commit's diff:
- the greenscreen's spill output (`key_spill`, `spill_out.wgsl`, `Node::Out` on `Slot::Src`);
- `channels_ycc` and `channels_ycc_merge` (`Channels::ycc`, `ChannelsMerge::ycc`, `channels_out.wgsl`,
  `channels_join.wgsl`);
- `kt_plugins_builtin::CHANNEL_ROUTING` and the four tests it exempts;
- t4307c and t4307d, the change's design D4/D11 and spec delta, the five catalogs, found-defects 938 and What's new.

I checked them against the OpenSpec change `fx-graph-outputs` and kt-app's UI checklist 1–43, which applies because
the change adds output dots, socket names and picker entries. Nothing was built or run.

**Verdict: merge-ok.** Two advisories follow.

## The change against its spec and design

- **Spill (D4).** Output 2 of the greenscreen is a matte of the key colour's excess in the picture as it came into the
  key.
  - The pass reads the barrier's `Slot::Src`, so the value is the spill before the despill, whatever the Spill slider
    says. That is what D4 states.
  - `f0` gets the cooked `[code, w, es, …]`, the same layout `key_px` reads. `key_spill` takes the permutation as
    `code % 6`, so the key's mode bits above 6 do not reach it.
  - It is 0 in the neutral branch (`es <= 0`), where a despill has nothing to take.
  - The output is computed only when a wire reads it (`g.outputs & 2`).
- **Y/Cb/Cr (D11).** I checked the arithmetic.
  - The split: `Y = 0.2126 R + 0.7152 G + 0.0722 B`, `Cb = (B − Y)/1.8556 + 128`, `Cr = (R − Y)/1.5748 + 128`.
  - The join's inputs are main = luma, input 0 = Cb (the shader's `g`), input 1 = Cr (`b`). It computes
    `R = Y + 1.5748 (Cr − 128)`, `B = Y + 1.8556 (Cb − 128)` and `G = (Y − 0.2126 R − 0.0722 B)/0.7152`. That is
    BT.709 full range, inverted correctly.
  - An unwired Cb or Cr is 128, so luma alone joins to the grey t4307d checks. Two 8-bit roundings hold the round trip
    to 2 codes, as the spec scenario says (RGB stays byte for byte, t4307b).
  - The alpha join pass is shared with the RGB kind.
- **Kinds of their own rather than a choice row (design).** This is right. An output's name is the kind's declaration,
  and a row would have left the dots saying Red over a luma.
- **found-defects 938.** The registry-wide cycles (t1052, t329) hold each kind to the deleted CPU composite's stored
  frames in registry order. A new kind took the next kind's frame there.
  - Taking the four routing kinds out, with their own byte and rounding tests (t4307b, t4307d), is a reasoned exemption
    for kinds those cycles never covered, not a weakening of them.
  - The row writes the class rule: a new kind in a stored-frame cycle needs its frames stored, or a reason to stand out,
    in the same commit.
  - The picker tests' exemption (no parameter, so no variant) is the same reasoning.

## UI checklist

- **21 (industry names):** Y/Cb/Cr split and join, Spill, "Y (luma)", "Cb (blue difference)" and
  "Cr (red difference)" are the industry words with the explanation in brackets.
- **11 (glyphs):** the new zh-Hans words use characters already in the catalog (“亮度”, “蓝”, “红”, “色差”, “溢”), so the CJK
  subset needs no rebuild.
- **33 (texts):** the socket names say what flows on each wire, and nothing else is added to a window.
- **Keywords:** the picker finds the kinds by ycbcr, yuv, luma and chroma in all five catalogs.
- **What's new:** the line is in human words and names what a person can do with the spill.

## Advisories (not merge conditions)

- **A1. t4307c tests the defaults only** (a green key, the balance at 0.5). `key_spill`'s permutation branches and the
  weight `w` are not exercised.
  - One more frame with a blue key and a balance off 0.5 would catch a wrong permutation or a swapped weight.
  - The test's expected formula would read the key's own parameters rather than the literals 0.5 and the green index.
- **A2. The spill is a Matte output with the value in every channel, alpha included.** That matches the key's matte
  and lets a Merge's Matte read it by luma or by alpha. Note in D4 that the spill output is not premultiplied with the
  keyed alpha, so a grade limited by it reaches the spilled edges whether or not the key kept them.
