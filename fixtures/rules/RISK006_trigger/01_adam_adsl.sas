/* Builds ADSL. Correct in isolation. */
data adam.adsl;
   set sdtm.dm;
   saffl = "Y";
run;
