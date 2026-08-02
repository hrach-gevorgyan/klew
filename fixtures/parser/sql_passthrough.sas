/* Pass-through SQL to a clinical database. The text inside `from connection
   to` is that database's dialect, not SAS — the tables named in it are not
   SAS datasets and must not become Dataset entities. The created SAS table
   is real, and its true source is external. */

proc sql;
   connect to oracle as edc (user=&dbuser password=&dbpass path="EDCPROD");

   create table work.raw_ae as
      select * from connection to edc
         (select subject_id,
                 ae_term,
                 onset_dt
            from clinical.adverse_events
           where study_id = 'ABC-001'
             and deleted_flag = 'N');

   execute (
      insert into clinical.extract_log (study_id, extract_dt)
      values ('ABC-001', sysdate)
   ) by edc;

   disconnect from edc;
quit;

data sdtm.ae_from_edc;
   set work.raw_ae;
run;
