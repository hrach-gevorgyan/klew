%assert_exists(data=raw.subuse, minobs=1);

proc sort data = raw.subuse out = work.su_raw;
   by subjid suseq;
run;

data sdtm.su;
   length STUDYID $8 DOMAIN $2 USUBJID $20 SUTRT $40 SUCAT $30
          SUDOSU $20 SUSTDTC SUENDTC $10 SUNCF $1;

   merge work.su_raw (in = a) sdtm.dm (in = b keep = SUBJID USUBJID);
   by subjid;
   if a;

   STUDYID = "&studyid";
   DOMAIN  = "SU";
   SUSEQ   = suseq;
   SUTRT   = upcase(strip(sutrt));
   SUCAT   = upcase(strip(sucat));
   SUDOSE  = input(sudose, ?? best.);
   SUDOSU  = upcase(sudosu);
   SUSTDTC = sustdtc;
   SUENDTC = suendtc;
   SUNCF   = upcase(substr(strip(current), 1, 1));

   keep STUDYID DOMAIN USUBJID SUSEQ SUTRT SUCAT SUDOSE SUDOSU
        SUSTDTC SUENDTC SUNCF;
run;
