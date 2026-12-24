import csv
import tempfile
import unittest
from pathlib import Path
from sync_bench import draw_frame, converge, quantile, synthetic, load
from verify_fixture import decode


class BenchTests(unittest.TestCase):
    def test_nearest_rank(self):
        self.assertEqual(quantile(list(range(1,101)),.95),95)
        self.assertIsNone(quantile([], .5))

    def test_missing_breaks_convergence(self):
        rows=[{"t":0,"event_t":0,"err":5},{"t":100,"event_t":0,"err":None},
              {"t":200,"event_t":0,"err":10},{"t":300,"event_t":0,"err":5}]
        self.assertEqual(converge(rows,"err",150,100,150),200)

    def test_sparse_sampling_breaks_convergence(self):
        rows=[{"t":0,"event_t":0,"err":5},{"t":500,"event_t":0,"err":5},
              {"t":550,"event_t":0,"err":5}]
        self.assertIsNone(converge(rows,"err",150,400,150))

    def test_raw_frame_counter(self):
        w,h=640,360
        for i in (0,1,450,899,4096):
            rgb=draw_frame(w,h,i)
            gray=bytes(rgb[::3])
            self.assertEqual(decode(gray,w,h),i)

    def test_strict_csv_time(self):
        with tempfile.TemporaryDirectory() as folder:
            good=Path(folder)/"synthetic.csv"
            bad=Path(folder)/"duplicate.csv"
            synthetic(good)
            with good.open(newline="") as f:
                reader=csv.DictReader(f)
                rows=list(reader)
            rows[1]["t_ms"]=rows[0]["t_ms"]
            with bad.open("w",newline="") as f:
                writer=csv.DictWriter(f,fieldnames=reader.fieldnames)
                writer.writeheader()
                writer.writerows(rows)
            with self.assertRaisesRegex(ValueError,"strictly increase"):
                load(bad,16.7)

if __name__=="__main__":
    unittest.main()
