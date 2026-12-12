import type { Filmstrip } from "@/ipc/types";
import { fileSrc } from "@/ipc/api";

/** One frame from a filmstrip sprite, scaled to the given height. */
export function filmTileStyle(fs: Filmstrip, index: number, height: number): React.CSSProperties {
  const i = Math.max(0, Math.min(fs.count - 1, index));
  const s = height / fs.tileH;
  const rows = Math.ceil(fs.count / fs.cols);
  return {
    backgroundImage: `url("${fileSrc(fs.path)}")`,
    backgroundSize: `${fs.cols * fs.tileW * s}px ${rows * fs.tileH * s}px`,
    backgroundPosition: `${-(i % fs.cols) * fs.tileW * s}px ${-Math.floor(i / fs.cols) * fs.tileH * s}px`,
    width: fs.tileW * s,
    height,
  };
}

export function FilmTile({ fs, index, height, className }: { fs: Filmstrip; index: number; height: number; className?: string }) {
  return <div className={className} style={filmTileStyle(fs, index, height)} />;
}
