data work.listing;
   set sdtm.dm;
   format sex $sexf. arm $trtf.;
run;
