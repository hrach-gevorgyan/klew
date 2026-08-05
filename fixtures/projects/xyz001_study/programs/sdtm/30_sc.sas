%assert_exists(data=raw.demog, minobs=1);

proc sort data = raw.demog out = work.sc_raw;
   by subjid;
run;

data sdtm.sc;
   length STUDYID $8 DOMAIN $2 USUBJID $20 SCTESTCD $8 SCTEST $40
          SCCAT $30 SCORRES $40 SCSTRESC $40;

   merge work.sc_raw (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID = "&studyid";
   DOMAIN  = "SC";
   SCCAT   = "SUBJECT CHARACTERISTIC";

   SCTESTCD = "EDULEVEL";
   SCTEST   = "Education Level";
   SCORRES  = strip(educrf);
   SCSTRESC = SCORRES;
   SCSEQ    = 1;
   output;

   SCTESTCD = "EMPLOY";
   SCTEST   = "Employment Status";
   SCORRES  = strip(employcrf);
   SCSTRESC = SCORRES;
   SCSEQ    = 2;
   output;

   keep STUDYID DOMAIN USUBJID SCSEQ SCTESTCD SCTEST SCCAT SCORRES SCSTRESC;
run;

proc sort data = sdtm.sc;
   by USUBJID SCSEQ;
run;
