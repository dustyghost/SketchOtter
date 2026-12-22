"""Local tracker. Only normalized face centres leave this process."""
import sys
import time

try:
    import cv2
    cv2.setNumThreads(1)
    detector = cv2.CascadeClassifier(
        cv2.data.haarcascades + "haarcascade_frontalface_default.xml"
    )
    if detector.empty():
        sys.exit(2)
except (ImportError, AttributeError):
    sys.exit(2)


def position(frame):
    height, width = frame.shape[:2]
    small = cv2.resize(frame, (320, max(1, round(height * 320 / width))))
    gray = cv2.equalizeHist(cv2.cvtColor(small, cv2.COLOR_BGR2GRAY))
    faces = detector.detectMultiScale(gray, 1.15, 5, minSize=(40, 40))
    if len(faces) != 1:
        return "lost"
    x, y, w, h = faces[0]
    # Mirror horizontal movement into the viewer's screen coordinates.
    return f"{0.5 - (x + w / 2) / 320} {(y + h / 2 - len(gray) / 2) / 320}"


if __name__ == "__main__":
    camera = cv2.VideoCapture(0)
    try:
        if not camera.isOpened():
            sys.exit(3)
        camera.set(cv2.CAP_PROP_BUFFERSIZE, 1)
        while True:
            start = time.monotonic()
            ok, frame = camera.read()
            if not ok:
                sys.exit(3)
            print(position(frame), flush=True)
            time.sleep(max(0, start + 0.05 - time.monotonic()))
    finally:
        camera.release()
