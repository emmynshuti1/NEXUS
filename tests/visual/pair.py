"""Stacks one region of the reference above the same region of a capture, enlarged. pair.py ref.png cap.png x0 y0 x1 y1 scale out.png"""
import sys, cv2, numpy as np
a, b = cv2.imread(sys.argv[1]), cv2.imread(sys.argv[2]); x0, y0, x1, y1 = map(int, sys.argv[3:7]); s = float(sys.argv[7])
f = lambda i: cv2.resize(i[y0:y1, x0:x1], None, fx=s, fy=s, interpolation=cv2.INTER_CUBIC)
A, B = f(a), f(b); cv2.imwrite(sys.argv[8], np.vstack([A, np.full((6, A.shape[1], 3), 255, np.uint8), B]))
