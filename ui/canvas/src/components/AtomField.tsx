import { useEffect, useRef } from "react";
import type { SnapshotPhase } from "../types/snapshot";

interface AtomFieldProps {
    phase: SnapshotPhase;
    connected: boolean;
}

export function AtomField({ phase, connected }: AtomFieldProps) {
    const canvasRef = useRef<HTMLCanvasElement | null>(null);

    useEffect(() => {
        const canvas = canvasRef.current;
        if (!canvas) return;
        const ctx = canvas.getContext("2d");
        if (!ctx) return;

        const reducedMotion = window.matchMedia("(prefers-reduced-motion: reduce)").matches;
        let rafId = 0;
        let simTime = 0;

        const draw = () => {
            const rect = canvas.getBoundingClientRect();
            const dpr = window.devicePixelRatio || 1;
            canvas.width = Math.max(1, Math.floor(rect.width * dpr));
            canvas.height = Math.max(1, Math.floor(rect.height * dpr));
            ctx.setTransform(dpr, 0, 0, dpr, 0, 0);

            const cx = rect.width * 0.52;
            const cy = rect.height * 0.52;
            const rx = Math.min(rect.width, rect.height) * 0.44;
            const ry = rx * 0.34;
            const isTrial = phase === "Trial";
            const isDegraded = phase === "Degraded";
            const baseRgb = isTrial ? "243, 180, 77" : "87, 227, 212";
            const alpha = isDegraded ? 0.25 : !connected ? 0.32 : 0.52;

            ctx.clearRect(0, 0, rect.width, rect.height);

            const orbits = [
                { tilt: 0.0, speed: 0.55, phaseOffset: 0.3, scale: 1.0, electrons: 2 },
                { tilt: 1.05, speed: -0.42, phaseOffset: 1.8, scale: 0.94, electrons: 2 },
                { tilt: -1.05, speed: 0.36, phaseOffset: 3.4, scale: 0.88, electrons: 2 }
            ];

            orbits.forEach((orb, idx) => {
                ctx.save();
                ctx.translate(cx, cy);
                ctx.rotate(orb.tilt + (reducedMotion ? 0 : simTime * 0.08 * (idx % 2 === 0 ? 1 : -1)));
                const a = rx * orb.scale;
                const b = ry * orb.scale;
                ctx.beginPath();
                ctx.ellipse(0, 0, a, b, 0, 0, Math.PI * 2);
                ctx.strokeStyle = `rgba(${baseRgb}, ${alpha * (idx === 0 ? 1 : 0.72)})`;
                ctx.lineWidth = idx === 0 ? 1.6 : 1.15;
                ctx.stroke();

                for (let e = 0; e < orb.electrons; e++) {
                    const angle =
                        (reducedMotion ? orb.phaseOffset : simTime * orb.speed + orb.phaseOffset) + e * Math.PI;
                    const depth = (Math.sin(angle) + 1) * 0.5;
                    ctx.beginPath();
                    ctx.arc(Math.cos(angle) * a, Math.sin(angle) * b, 3.2 + depth * 2.4, 0, Math.PI * 2);
                    ctx.fillStyle = `rgba(${idx === 2 ? "243, 180, 77" : baseRgb}, ${0.35 + depth * 0.65})`;
                    ctx.fill();
                }
                ctx.restore();
            });

            const haloR = rx * 1.06 + (reducedMotion ? 0 : Math.sin(simTime * 1.6) * 5);
            ctx.beginPath();
            ctx.arc(cx, cy, haloR, 0, Math.PI * 2);
            ctx.strokeStyle = `rgba(118, 206, 222, ${alpha * 0.35})`;
            ctx.lineWidth = 1;
            ctx.stroke();

            const pulse = reducedMotion ? 0 : Math.sin(simTime * 2.6) * 2.2;
            const glow = ctx.createRadialGradient(cx, cy, 2, cx, cy, 28 + pulse * 3);
            glow.addColorStop(0, `rgba(${baseRgb}, 0.85)`);
            glow.addColorStop(1, `rgba(${baseRgb}, 0)`);
            ctx.beginPath();
            ctx.arc(cx, cy, 28 + pulse * 3, 0, Math.PI * 2);
            ctx.fillStyle = glow;
            ctx.fill();

            ctx.beginPath();
            ctx.arc(cx, cy, 8.5 + pulse * 0.5, 0, Math.PI * 2);
            ctx.fillStyle = isTrial ? "#f3b44d" : "#57e3d4";
            ctx.fill();

            if (!reducedMotion) {
                simTime = (simTime + (isDegraded ? 0.014 : 0.032)) % (Math.PI * 200);
                rafId = window.requestAnimationFrame(draw);
            }
        };

        draw();
        window.addEventListener("resize", draw);
        return () => {
            window.removeEventListener("resize", draw);
            if (rafId) window.cancelAnimationFrame(rafId);
        };
    }, [phase, connected]);

    return <canvas id="field-canvas" ref={canvasRef} />;
}
