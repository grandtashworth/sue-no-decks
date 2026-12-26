// Opens a Guitar Pro 5 file with TuxGuitar's own reader and prints what it found, a line a track:
// name, strings, bars, then every note as bar:pitch (~ for one held over).
//   java -cp '/usr/share/tuxguitar/lib/*:/usr/share/tuxguitar/plugins/*' tests/ReadTab.java song.gp5
import java.io.*;
import org.herac.tuxguitar.io.base.TGSongReaderHandle;
import org.herac.tuxguitar.io.gtp.*;
import org.herac.tuxguitar.song.factory.TGFactory;
import org.herac.tuxguitar.song.models.*;

public class ReadTab {
    public static void main(String[] a) throws Exception {
        TGSongReaderHandle h = new TGSongReaderHandle();
        h.setFactory(new TGFactory());
        h.setInputStream(new BufferedInputStream(new FileInputStream(a[0])));
        new GP5InputStream(new GTPSettings()).read(h);
        TGSong s = h.getSong();
        System.out.println(s.getName() + " | " + s.getArtist() + " | " + s.getMeasureHeader(0).getTempo().getValue());
        for (int t = 0; t < s.countTracks(); t++) {
            TGTrack k = s.getTrack(t);
            StringBuilder o = new StringBuilder(k.getName() + " | " + k.stringCount() + " | " + k.countMeasures() + " |");
            for (int m = 0; m < k.countMeasures(); m++) {
                TGMeasure b = k.getMeasure(m);
                for (int i = 0; i < b.countBeats(); i++)
                    for (int v = 0; v < TGBeat.MAX_VOICES; v++)
                        for (TGNote n : (java.util.List<TGNote>) (java.util.List<?>) b.getBeat(i).getVoice(v).getNotes())
                            o.append(" " + (m + 1) + ":" + (k.getString(n.getString()).getValue() + n.getValue()) + (n.isTiedNote() ? "~" : ""));
            }
            System.out.println(o);
        }
    }
}
