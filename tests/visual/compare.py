"""Compares captures with the private references. Usage: compare.py <references> <captures> <out>
Writes side-by-side, overlay and difference images, and prints SSIM and mean colour error for each named region."""
import sys, json, os
import numpy as np, cv2
R = {
 'dashboard': dict(header=(0,0,1678,90), sidebar=(14,92,287,922), hero=(300,92,1248,388), feed=(1258,92,1663,443), cards=(302,400,1024,620), timeline=(1031,400,1663,620), monitor=(300,627,835,845), quick=(842,627,1242,845), recent=(1252,627,1663,845), command=(300,853,1663,922)),
 'assistant': dict(header=(0,0,1678,90), sidebar=(14,92,287,922), chathead=(298,92,1272,168), chat=(322,170,1248,797), input=(314,808,1257,894), core=(1283,92,1662,444), stats=(1283,450,1662,697), actions=(1283,699,1662,889)),
 'system': dict(header=(0,0,1678,90), sidebar=(14,92,287,922), gauges=(298,92,1129,460), statistics=(1140,92,1662,460), activity=(299,470,908,726), information=(919,470,1298,726), hardware=(1308,470,1662,726), logs=(299,737,1070,913), quick=(1081,737,1662,913)),
 'activity': dict(header=(0,0,1678,90), sidebar=(14,92,287,922), head=(301,91,1243,170), stream=(305,172,1240,805), input=(316,808,1230,900), feed=(1260,91,1663,448), logs=(1260,456,1663,669), actions=(1260,677,1663,886)),
}
def ssim(a, b):
    a, b = a.astype(np.float64), b.astype(np.float64); C1, C2 = 6.5025, 58.5225
    g = lambda x: cv2.GaussianBlur(x, (11, 11), 1.5)
    ma, mb = g(a), g(b); sa, sb, sab = g(a*a)-ma*ma, g(b*b)-mb*mb, g(a*b)-ma*mb
    return float((((2*ma*mb+C1)*(2*sab+C2))/((ma*ma+mb*mb+C1)*(sa+sb+C2))).mean())
ref, cap, out = sys.argv[1:4]; os.makedirs(out, exist_ok=True); report = {}
for s, regs in R.items():
    if not os.path.exists(f'{cap}/{s}.png'): continue
    a, b = cv2.imread(f'{ref}/{s}.png'), cv2.imread(f'{cap}/{s}.png')
    ga, gb = cv2.cvtColor(a, 6), cv2.cvtColor(b, 6)
    row = {'whole': (ssim(ga, gb), a.reshape(-1,3).mean(0)[::-1]-b.reshape(-1,3).mean(0)[::-1])}
    for n, (x0, y0, x1, y1) in regs.items():
        A, B = a[y0:y1, x0:x1], b[y0:y1, x0:x1]
        row[n] = (ssim(ga[y0:y1, x0:x1], gb[y0:y1, x0:x1]), A.reshape(-1,3).mean(0)[::-1]-B.reshape(-1,3).mean(0)[::-1])
    print(f'{s:10s}', '  '.join(f"{n} {v[0]:.2f}({v[1][0]:+.0f},{v[1][1]:+.0f},{v[1][2]:+.0f})" for n, v in row.items()))
    report[s] = {n: {'ssim': round(v[0], 3), 'meanColourDifference': [round(float(c), 1) for c in v[1]]} for n, v in row.items()}
    cv2.imwrite(f'{out}/{s}-overlay.png', cv2.addWeighted(a, .5, b, .5, 0))
    cv2.imwrite(f'{out}/{s}-difference.png', np.clip(cv2.absdiff(a, b).astype(int)*2, 0, 255).astype(np.uint8))
    cv2.imwrite(f'{out}/{s}-side.png', np.vstack([a, b]))
json.dump(report, open(f'{out}/metrics.json', 'w'), indent=1)
