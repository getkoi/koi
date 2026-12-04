// The koi's raster art, imported so the build names each file by its content
// and the CDN can keep it for a year (/assets/**). The 640 still is the 960
// engraving resized (sharp, webp quality 78); the film is baked by
// scripts/render-koi-fallback.ts.
import sumi480 from "../assets/pond/sumi-480.webp";
import sumi640 from "../assets/pond/sumi-640.webp";
import sumi960 from "../assets/pond/sumi-960.webp";
import sumiFilm from "../assets/pond/sumi-swim.webp";
import gin480 from "../assets/pond/gin-480.webp";
import gin640 from "../assets/pond/gin-640.webp";
import gin960 from "../assets/pond/gin-960.webp";
import ginFilm from "../assets/pond/gin-swim.webp";
import type { Fish } from "./swim-path";

const art = {
  sumi: { stills: { 480: sumi480, 640: sumi640, 960: sumi960 }, film: sumiFilm },
  gin: { stills: { 480: gin480, 640: gin640, 960: gin960 }, film: ginFilm },
};

export const koiStill = (fish: Fish) => art[fish].stills[480];
export const koiStillSet = (fish: Fish) =>
  Object.entries(art[fish].stills)
    .map(([width, url]) => `${url} ${width}w`)
    .join(", ");
export const koiFilm = (fish: Fish) => art[fish].film;
