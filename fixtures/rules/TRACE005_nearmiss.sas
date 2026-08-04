/*---------------------------------------------------------------------------
  NEAR-MISS — every step is written out, and the two words that look like the
  trigger are not it.

  `execute` here is the PROC SQL statement, which passes a command to a
  database and has nothing to do with generating SAS code. A rule matching on
  the word alone would fire on it, and on every pass-through query in every
  study that talks to a database.
  ---------------------------------------------------------------------------*/

proc sql;
   connect to oracle as raw (user=&user password=&pw path=&path);

   execute (
      delete from staging_ae where load_id = 0
   ) by oracle;

   create table work.ae as
      select * from connection to oracle
        (select usubjid, aeterm, aestdtc from staging_ae);

   disconnect from oracle;
quit;

data sdtm.ae;
   set work.ae;
   length STUDYID $20 DOMAIN $2;
   STUDYID = "ABC-001";
   DOMAIN  = "AE";
run;
