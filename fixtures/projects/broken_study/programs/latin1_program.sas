/* Legacy program saved as Latin-1. The comment holds an accented
   character and a degree sign: café, 37°C. */

data work.legacy_encoded;
   set sdtm.vs;
   length note $ 40;
   note = "Temperature in °C";
run;
