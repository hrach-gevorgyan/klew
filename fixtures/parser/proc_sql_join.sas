/* Several joins in one statement, mixing inner and left, with aliases that
   shadow nothing and a library-qualified table on both sides. Every table in
   every from/join clause is a read. */

proc sql;

   create table adam.adae_enriched as
      select a.usubjid,
             a.aedecod,
             a.aesev,
             s.trt01p,
             s.age,
             d.siteid,
             l.lbstresn as baseline_alt
        from sdtm.ae            as a
       inner join adam.adsl     as s  on a.usubjid = s.usubjid
        left join sdtm.dm       as d  on a.usubjid = d.usubjid
        left join work.lb_base  as l  on a.usubjid = l.usubjid
                                     and l.lbtestcd = "ALT"
       where s.saffl = "Y"
       order by a.usubjid, a.aedecod;

quit;
