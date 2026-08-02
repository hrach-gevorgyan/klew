data work.before_comment;
   set sdtm.dm;
run;

/* This comment is never closed. Everything below is inside it as far as SAS
   is concerned, including what looks like two perfectly good steps.

data work.swallowed;
   set sdtm.ae;
run;

proc sort data=work.swallowed;
   by usubjid;
run;
