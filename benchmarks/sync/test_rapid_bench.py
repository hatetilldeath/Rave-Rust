import unittest
from rapid_bench import settle

def row(t, **kw):
    return dict(abs_t=t, auth_rev=8, auth_play=1, clock_error=25, revision="8",
                generation="2", connected="1", room_play="1", player_play="1",
                seeking="0", snapshot_age_ms="20", **kw)

class RapidSettleTests(unittest.TestCase):
    def timeline(self):
        return [row(100+x) for x in range(0,801,100)]
    def test_correct_mode_revision_and_epoch(self):
        self.assertEqual(settle(self.timeline(),100,1000,8,2),0)
    def test_requires_connected_matching_mode_not_seeking(self):
        for field,value in [("connected","0"),("player_play","0"),("seeking","1"),
                            ("revision","7"),("generation","1"),("snapshot_age_ms","501")]:
            rows=self.timeline()
            for r in rows:r[field]=value
            self.assertIsNone(settle(rows,100,1000,8,2), field)
    def test_gap_resets_hold(self):
        rows=[row(t) for t in [100,200,300,500,600,700,800,900]]
        self.assertEqual(settle(rows,100,1000,8,2),400)
    def test_clock_error_never_hidden(self):
        rows=self.timeline()
        rows[3]["clock_error"]=151
        self.assertEqual(settle(rows,100,1000,8,2),400)
    def test_latest_not_superseded(self):
        rows=self.timeline()
        for r in rows:r["auth_rev"]=9
        self.assertIsNone(settle(rows,100,1000,8,2))
if __name__=="__main__":
    unittest.main()

