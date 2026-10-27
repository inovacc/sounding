// The informative charts, drawn with D3: horizontal bars, monthly columns and the T-shirt
// scale. One series each, in the app accent (validated against both surfaces, 3:1 or more), so
// no legend; text in text tokens. Marks grow from their baseline when they appear and move to
// their new values when the data changes, unless the system asks for reduced motion. Every
// chart has a hover tooltip and a hidden table for screen readers.
import { useEffect, useMemo, useRef } from "react";
import * as d3 from "d3";

export interface Datum {
  label: string;
  value: number;
  /** What the tip of the bar and the tooltip say; the value when absent. */
  text?: string;
  /** More detail for the tooltip. */
  detail?: string;
}

const BAR = 16; // <= 24px marks
const GAP = 10;
const ROUND = 4;

function duration() {
  return matchMedia("(prefers-reduced-motion: reduce)").matches ? 0 : 650;
}

/** A bar whose data end is rounded and whose baseline end is square. */
function hbarPath(w: number, h: number) {
  const r = Math.min(ROUND, w / 2, h / 2);
  if (w <= 0) return `M0,0h0v${h}h0Z`;
  return `M0,0h${w - r}a${r},${r} 0 0 1 ${r},${r}v${h - 2 * r}a${r},${r} 0 0 1 ${-r},${r}h${-(w - r)}Z`;
}

function vbarPath(w: number, h: number) {
  const r = Math.min(ROUND, w / 2, h / 2);
  if (h <= 0) return `M0,0h${w}v0h${-w}Z`;
  return `M0,${h}v${-(h - r)}a${r},${r} 0 0 1 ${r},${-r}h${w - 2 * r}a${r},${r} 0 0 1 ${r},${r}v${h - r}Z`;
}

function useTooltip(host: React.RefObject<HTMLDivElement | null>) {
  return useMemo(() => ({
    show(e: MouseEvent, d: Datum) {
      const tip = host.current?.querySelector<HTMLDivElement>(".chart-tip");
      if (!tip || !host.current) return;
      const box = host.current.getBoundingClientRect();
      tip.replaceChildren();
      const a = document.createElement("strong");
      a.textContent = d.label;
      const b = document.createElement("span");
      b.textContent = d.text ?? String(d.value);
      tip.append(a, b);
      if (d.detail) {
        const c = document.createElement("span");
        c.className = "muted";
        c.textContent = d.detail;
        tip.append(c);
      }
      tip.style.display = "flex";
      const x = Math.min(e.clientX - box.left + 12, box.width - tip.offsetWidth - 4);
      tip.style.left = `${Math.max(0, x)}px`;
      tip.style.top = `${e.clientY - box.top + 12}px`;
    },
    hide() {
      const tip = host.current?.querySelector<HTMLDivElement>(".chart-tip");
      if (tip) tip.style.display = "none";
    },
  }), [host]);
}

function Table({ caption, data }: { caption: string; data: Datum[] }) {
  return (
    <table className="sr-only">
      <caption>{caption}</caption>
      <tbody>
        {data.map((d) => (
          <tr key={d.label}>
            <th scope="row">{d.label}</th>
            <td>{d.text ?? d.value}</td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** Horizontal bars, one row per datum: label, bar from a common baseline, value at the tip. */
export function BarChart({ data, max, caption }: { data: Datum[]; max?: number; caption: string }) {
  const host = useRef<HTMLDivElement>(null);
  const svg = useRef<SVGSVGElement>(null);
  const tip = useTooltip(host);

  useEffect(() => {
    const el = svg.current;
    const box = host.current;
    if (!el || !box) return;
    const draw = () => {
      const width = box.clientWidth;
      const labelW = Math.min(170, width * 0.32);
      const valueW = Math.min(150, width * 0.28);
      const plotW = Math.max(40, width - labelW - valueW - 16);
      const height = data.length * (BAR + GAP);
      const x = d3.scaleLinear().domain([0, max ?? d3.max(data, (d) => d.value) ?? 1]).range([0, plotW]).clamp(true);
      const root = d3.select(el).attr("width", width).attr("height", height).attr("viewBox", `0 0 ${width} ${height}`);
      const rows = root
        .selectAll<SVGGElement, Datum>("g.row")
        .data(data, (d) => d.label)
        .join((enter) => {
          const g = enter.append("g").attr("class", "row");
          g.append("rect").attr("class", "track");
          g.append("path").attr("class", "mark").attr("d", hbarPath(0, BAR));
          g.append("text").attr("class", "lbl");
          g.append("text").attr("class", "val");
          g.append("rect").attr("class", "hit");
          return g;
        });
      rows.attr("transform", (_, i) => `translate(0,${i * (BAR + GAP)})`);
      rows
        .select<SVGTextElement>("text.lbl")
        .attr("x", labelW - 8)
        .attr("y", BAR / 2)
        .attr("text-anchor", "end")
        .attr("dominant-baseline", "central")
        .text((d) => (d.label.length > 24 ? `${d.label.slice(0, 23)}…` : d.label));
      rows.select("rect.track").attr("x", labelW).attr("width", plotW).attr("height", BAR).attr("rx", ROUND);
      rows
        .select<SVGPathElement>("path.mark")
        .attr("transform", `translate(${labelW},0)`)
        .transition()
        .duration(duration())
        .ease(d3.easeCubicOut)
        .attrTween("d", function (d) {
          const prev = Number(this.getAttribute("data-w") ?? 0);
          const next = Math.max(2, x(d.value));
          const i = d3.interpolateNumber(prev, next);
          // Record the width drawn on every frame, so a redraw that interrupts this one (the
          // resize observer fires right after the first draw) continues from where it is.
          return (t) => {
            const w = i(t);
            this.setAttribute("data-w", String(w));
            return hbarPath(w, BAR);
          };
        });
      rows
        .select<SVGTextElement>("text.val")
        .attr("x", labelW + plotW + 8)
        .attr("y", BAR / 2)
        .attr("dominant-baseline", "central")
        .text((d) => d.text ?? String(d.value));
      rows
        .select<SVGRectElement>("rect.hit")
        .attr("width", width)
        .attr("height", BAR + GAP)
        .attr("y", -GAP / 2)
        .on("mousemove", (e: MouseEvent, d) => tip.show(e, d))
        .on("mouseleave", () => tip.hide());
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(box);
    return () => ro.disconnect();
  }, [data, max, tip]);

  return (
    <div className="chart" ref={host}>
      <svg ref={svg} role="img" aria-label={caption} />
      <div className="chart-tip t-body-sm" role="tooltip" />
      <Table caption={caption} data={data} />
    </div>
  );
}

/** Columns over time from one baseline, with the extreme labelled on its cap. */
export function ColumnChart({ data, caption }: { data: Datum[]; caption: string }) {
  const host = useRef<HTMLDivElement>(null);
  const svg = useRef<SVGSVGElement>(null);
  const tip = useTooltip(host);

  useEffect(() => {
    const el = svg.current;
    const box = host.current;
    if (!el || !box) return;
    const draw = () => {
      const width = box.clientWidth;
      const height = 180;
      const m = { top: 18, right: 4, bottom: 24, left: 32 };
      const x = d3
        .scaleBand()
        .domain(data.map((d) => d.label))
        .range([m.left, width - m.right])
        .paddingInner(0.25);
      const bw = Math.min(24, x.bandwidth());
      const top = d3.max(data, (d) => d.value) ?? 1;
      const y = d3.scaleLinear().domain([0, top]).nice(4).range([height - m.bottom, m.top]);
      const root = d3.select(el).attr("width", width).attr("height", height).attr("viewBox", `0 0 ${width} ${height}`);
      root
        .selectAll<SVGGElement, null>("g.grid")
        .data([null])
        .join("g")
        .attr("class", "grid")
        .attr("transform", `translate(${m.left},0)`)
        .call((g) =>
          g
            .call(
              d3
                .axisLeft(y)
                .ticks(4)
                .tickSize(-(width - m.left - m.right))
                .tickFormat((v) => d3.format("~s")(v as number)),
            )
            .call((s) => s.select(".domain").remove()),
        );
      const bars = root
        .selectAll<SVGGElement, Datum>("g.col")
        .data(data, (d) => d.label)
        .join((enter) => {
          const g = enter.append("g").attr("class", "col");
          g.append("path").attr("class", "mark").attr("d", vbarPath(bw, 0));
          g.append("text").attr("class", "lbl");
          g.append("text").attr("class", "val");
          g.append("rect").attr("class", "hit");
          return g;
        });
      bars.attr("transform", (d) => `translate(${(x(d.label) ?? 0) + (x.bandwidth() - bw) / 2},0)`);
      bars
        .select<SVGPathElement>("path.mark")
        .transition()
        .duration(duration())
        .delay((_, i) => (duration() ? i * 35 : 0))
        .ease(d3.easeCubicOut)
        .attrTween("d", function (d) {
          const prev = Number(this.getAttribute("data-h") ?? 0);
          const next = Math.max(2, y(0) - y(d.value));
          const i = d3.interpolateNumber(prev, next);
          return (t) => {
            const h = i(t);
            this.setAttribute("data-h", String(h));
            this.setAttribute("transform", `translate(0,${y(0) - h})`);
            return vbarPath(bw, h);
          };
        });
      bars
        .select<SVGTextElement>("text.lbl")
        .attr("x", bw / 2)
        .attr("y", height - 6)
        .attr("text-anchor", "middle")
        .text((d, i) => (data.length <= 6 || i % 2 === data.length % 2 || i === data.length - 1 ? d.label.slice(2) : ""));
      bars
        .select<SVGTextElement>("text.val")
        .attr("x", bw / 2)
        .attr("y", (d) => y(d.value) - 5)
        .attr("text-anchor", "middle")
        .text((d) => (d.value === top || data.length === 1 ? d.text ?? String(d.value) : ""));
      bars
        .select<SVGRectElement>("rect.hit")
        .attr("x", -(x.bandwidth() - bw) / 2)
        .attr("width", x.bandwidth())
        .attr("y", m.top)
        .attr("height", height - m.top - m.bottom)
        .on("mousemove", (e: MouseEvent, d) => tip.show(e, d))
        .on("mouseleave", () => tip.hide());
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(box);
    return () => ro.disconnect();
  }, [data, tip]);

  return (
    <div className="chart" ref={host}>
      <svg ref={svg} role="img" aria-label={caption} />
      <div className="chart-tip t-body-sm" role="tooltip" />
      <Table caption={caption} data={data} />
    </div>
  );
}

const BANDS: { size: string; from: number; to: number }[] = [
  { size: "XS", from: 0, to: 15 },
  { size: "S", from: 15, to: 30 },
  { size: "M", from: 30, to: 45 },
  { size: "L", from: 45, to: 60 },
  { size: "XL", from: 60, to: 80 },
  { size: "XXL", from: 80, to: 100 },
];

/** The 0–100 scale cut into the analyzer's T-shirt bands, with a marker that travels to the score. */
export function TshirtScale({ score, size }: { score: number; size: string }) {
  const host = useRef<HTMLDivElement>(null);
  const svg = useRef<SVGSVGElement>(null);

  useEffect(() => {
    const el = svg.current;
    const box = host.current;
    if (!el || !box) return;
    const draw = () => {
      const width = Math.max(240, box.clientWidth);
      const height = 62;
      const x = d3.scaleLinear().domain([0, 100]).range([2, width - 2]);
      const root = d3.select(el).attr("width", width).attr("height", height).attr("viewBox", `0 0 ${width} ${height}`);
      root
        .selectAll<SVGRectElement, (typeof BANDS)[number]>("rect.band")
        .data(BANDS)
        .join("rect")
        .attr("class", (b) => `band${b.size === size ? " on" : ""}`)
        .attr("x", (b) => x(b.from) + 1)
        .attr("width", (b) => x(b.to) - x(b.from) - 2)
        .attr("y", 26)
        .attr("height", 14)
        .attr("rx", ROUND);
      root
        .selectAll<SVGTextElement, (typeof BANDS)[number]>("text.band-lbl")
        .data(BANDS)
        .join("text")
        .attr("class", "band-lbl")
        .attr("x", (b) => (x(b.from) + x(b.to)) / 2)
        .attr("y", 56)
        .attr("text-anchor", "middle")
        .text((b) => b.size);
      const marker = root
        .selectAll<SVGGElement, number>("g.marker")
        .data([score])
        .join((enter) => {
          const g = enter.append("g").attr("class", "marker").attr("transform", `translate(${x(0)},0)`);
          g.append("path").attr("d", "M-6,3h12l-6,9z");
          g.append("text").attr("class", "marker-val").attr("y", -2).attr("text-anchor", "middle");
          return g;
        });
      marker.select("text").text(score.toFixed(1));
      marker.transition().duration(duration() * 1.6).ease(d3.easeCubicOut).attr("transform", `translate(${x(score)},12)`);
    };
    draw();
    const ro = new ResizeObserver(draw);
    ro.observe(box);
    return () => ro.disconnect();
  }, [score, size]);

  return (
    <div className="chart tshirt-scale" ref={host}>
      <svg ref={svg} role="img" aria-label={`Complejidad ${score.toFixed(1)} de 100, talla ${size}`} />
    </div>
  );
}
